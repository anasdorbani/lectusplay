import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../demo_home.dart';
import '../home_sync.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import '../rust/api/home.dart' show typedAddress;
import '../start.dart';
import 'devices.dart';
import 'services.dart';
import 'sign_in.dart' show Entry, Turning;
import 'time_up.dart' show askAdmin;

/// Signing in to a home with a name and a password. The home is found by itself; on a new one the first person makes the account of the admin, or goes on without.
/// Afterwards the app is open as that person. Who joined with a code or without a login only comes back from here.
class LoginPage extends StatefulWidget {
  const LoginPage({super.key, this.found = const [], this.here = false});

  /// Homes that were found already; otherwise it looks for them.
  final List<FoundHome> found;

  /// This device is the home itself: the page only closes itself afterwards.
  final bool here;
  @override
  State<LoginPage> createState() => _LoginState();
}

class _LoginState extends State<LoginPage> {
  late final Library lib = LibraryOf.read(context);
  late final Homes home = homeOf(lib);
  final address = TextEditingController(), name = TextEditingController(), password = TextEditingController();
  final names = FocusNode(), passwords = FocusNode();
  StreamSubscription<Looking>? _sub;
  Timer? clock;
  late List<FoundHome> found = widget.found;
  late FoundHome? at = found.firstOrNull;

  /// [over]: looked everywhere. [typing]: the address is typed.
  late bool over = found.isNotEmpty, typing = false, busy = false, shown = false;
  int seconds = 0;
  String? noHome, noName, noPassword;
  bool get make => !typing && (at?.new_ ?? false);

  /// The account of this device goes to a new home: nothing has to be typed.
  bool get brings => make && home.account != null;
  Person get _admin => lib.people.firstWhere((p) => p.admin, orElse: () => lib.people.first);

  /// Who has a name here only chooses a password.
  void _fill() { if (make && name.text.isEmpty && _admin.name != 'Me') name.text = _admin.name; }

  @override
  void initState() {
    super.initState();
    Start.hold();
    _fill();
    if (found.isEmpty) WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _look(); });
  }

  @override
  void dispose() {
    _sub?.cancel(); clock?.cancel();
    if (widget.found.isEmpty) home.stopFinding();
    for (final c in [address, name, password]) { c.dispose(); }
    names.dispose(); passwords.dispose();
    Start.release();
    super.dispose();
  }

  void _look() {
    _sub?.cancel();
    setState(() { over = typing = false; found = const []; at = null; noHome = null; });
    void end() { if (mounted && !over) setState(() { over = true; typing = at == null; }); }
    _sub = home.find().listen((l) {
      if (l.found case final f? when mounted) setState(() { found = [...found, f]; at ??= f; _fill(); });
    }, onError: (_) => end(), onDone: end);
  }

  /// The other homes, or an address.
  void _choose() => panel<void>(context, 'Your home', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    for (final f in found) Line('server', f.name, value: f.address, chosen: !typing && f == at, onTap: () { Navigator.pop(c); setState(() { at = f; typing = false; noHome = null; _fill(); }); }),
    Line('pencil', 'Type an address', onTap: () { Navigator.pop(c); setState(() { typing = true; noHome = null; }); }),
    Line('reload', 'Look again', onTap: () { Navigator.pop(c); _look(); }),
  ]));

  FoundHome? _where() {
    if (!typing) { if (at == null) setState(() => noHome = 'Still looking for your home'); return at; }
    final a = home is DemoHome ? address.text.trim() : typedAddress(typed: address.text);
    if (a == null || a.isEmpty) { setState(() => noHome = 'This is not an address. It looks like 192.168.1.20'); return null; }
    return FoundHome(address: a, id: '', name: '', new_: false);
  }

  Future<void> _go() async {
    if (busy || seconds > 0) return;
    if (brings) return _bring(at!);
    final n = name.text.trim(), p = password.text, to = _where();
    setState(() {
      noName = n.isEmpty ? 'Type your name' : null;
      noPassword = p.isEmpty ? 'Type your password' : make && p.characters.length < 6 ? 'At least 6 characters' : null;
    });
    if (noName != null) return names.requestFocus();
    if (noPassword != null) return passwords.requestFocus();
    if (to == null) return;
    setState(() { busy = true; noHome = null; });
    try {
      final String who;
      if (make) {
        who = _admin.id;
        await home.setUp(to.address, n, p);
      } else {
        who = await home.login(to.address, n, p);
      }
      TextInput.finishAutofillContext();
      if (widget.here) { if (mounted) Navigator.pop(context); return; }
      Start.enter(lib, who);
      if (mounted) Navigator.of(context).popUntil((r) => r.isFirst);
    } catch (e) {
      if (mounted) _wrong(e, to);
    }
  }

  /// Whoever watches here goes on watching: nobody becomes the admin by this.
  Future<void> _bring(FoundHome to) async {
    if (!await askAdmin(context) || !mounted) return;
    setState(() { busy = true; noHome = null; });
    try {
      await home.join(to.address);
      if (mounted) widget.here ? Navigator.pop(context) : Navigator.of(context).popUntil((r) => r.isFirst);
    } catch (e) { if (mounted) _wrong(e, to); }
  }

  void _wrong(Object e, FoundHome to) {
    final code = e is NoHome ? e.code : '', words = e is NoHome ? e.words : 'That did not work. Try again.';
    setState(() {
      busy = false;
      switch (code) {
        case 'new': at = FoundHome(address: to.address, id: to.id, name: to.name, new_: true); typing = false; _fill(); // nobody is there yet
        case 'own' || 'code' when make: at = FoundHome(address: to.address, id: to.id, name: to.name, new_: false, logins: true); noHome = 'Somebody has set it up already. Sign in'; // meanwhile
        case 'login': noPassword = to.id.isNotEmpty && !to.logins ? 'Nobody has an account there yet. Use a code' : 'The name or the password is not right';
        case 'many': _wait(words);
        case 'name': noName = words;
        case 'short': noPassword = words;
        default: noHome = words;
      }
    });
    if (code == 'login') { password.selection = TextSelection(baseOffset: 0, extentOffset: password.text.length); passwords.requestFocus(); }
  }

  /// Counts down what the home said, such as "43 seconds" or "5 minutes".
  void _wait(String words) {
    final m = RegExp(r'(\d+)\s*(m)?').firstMatch(words);
    if (m == null) { noPassword = words; return; }
    seconds = int.parse(m[1]!) * (m[2] == null ? 1 : 60);
    clock?.cancel();
    clock = Timer.periodic(const Duration(seconds: 1), (t) { setState(() => seconds--); if (seconds <= 0) t.cancel(); });
  }

  Future<void> _without() async {
    setState(() { busy = true; noHome = null; });
    try { await home.join(at!.address); if (mounted) Navigator.pop(context); } catch (e) { if (mounted) _wrong(e, at!); }
  }

  void _code(bool code) {
    final pages = Navigator.of(context), to = typing && address.text.trim().isEmpty ? null : _where();
    pages.push(MaterialPageRoute<void>(builder: (_) => JoinHome(at: to, code: code, onDone: () => pages..pop()..pop(), onNew: (f) { pages.pop(); setState(() { at = f; typing = false; noHome = null; _fill(); }); })));
  }

  // ---- what it looks like

  @override
  Widget build(BuildContext context) {
    final s = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), wide = s.width >= 900 && s.width > s.height, phone = s.shortestSide < 600;
    final k = wide ? min(s.width / 1440, s.height / 900).clamp(.8, 1.5) : 1.0, back = Navigator.of(context).canPop() && !busy;
    final form = AutofillGroup(child: ConstrainedBox(constraints: BoxConstraints(maxWidth: 420 * k), child: _form(wide ? 38 * k : phone ? 38 : 42)));
    if (!wide) {
      return Scaffold(backgroundColor: const Color(0xFF000000), body: Stack(children: [
        Align(alignment: phone ? Alignment.topCenter : Alignment.center, child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(24 + pad.left, pad.top + (s.height < 480 ? 20 : 88), 24 + pad.right, pad.bottom + 28), child: form)),
        if (back) Positioned(left: 24 + pad.left, top: max(pad.top, 10) + 10, child: Round('left', 'Back', () => Navigator.maybePop(context))),
      ]));
    }
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Stack(fit: StackFit.expand, children: [
      ExcludeSemantics(child: Opacity(opacity: .6, child: Image.asset('assets/start/wall.webp', fit: BoxFit.cover, alignment: Alignment.centerRight, filterQuality: FilterQuality.medium))),
      const Fade(LinearGradient(colors: [Color(0x33000000), Color(0xBF000000), Color(0xFF000000)], stops: [0, .42, .6])),
      Positioned(left: 64 * k + pad.left, top: 56 * k, child: Row(spacing: 18, children: [if (back) Round('left', 'Back', () => Navigator.maybePop(context)), Logo(height: 34 * k)])),
      Align(alignment: Alignment.centerRight, child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(24, 24, min(130 * k, s.width * .09) + pad.right, 24), child: SizedBox(width: 420 * k, child: form))),
    ]));
  }

  Widget _form(double size) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Semantics(header: true, child: Text(make ? 'Set up your home' : 'Sign in', style: type(size, 700, const Color(0xFFFFFFFF), (size * 1.2).roundToDouble(), -.5))),
    if (make) Padding(padding: const EdgeInsets.only(top: 6), child: Text(brings ? 'Your account goes there, ${home.account}. You sign in with it on your other devices.' : 'Choose a password. You sign in with it on your other devices.', style: type(16, 500, Hue.soft, 23))),
    const SizedBox(height: 20),
    if (typing) ...[
      if (over && found.isEmpty) Padding(padding: const EdgeInsets.only(bottom: 16), child: Text('No home was found by itself. Is it on, and in the same network?', style: type(16, 500, Hue.soft, 23))),
      Entry('Address of your home', address, error: noHome, keyboard: TextInputType.url, enabled: !busy, onDone: names.requestFocus,
        button: Round('reload', 'Look again', busy ? null : _look, inner: 20, color: const Color(0x00000000))),
    ] else ...[
      if (!kIsWeb) _place(), // the one this page came from
      if (noHome case final n?) Padding(padding: const EdgeInsets.only(top: 8), child: Semantics(liveRegion: true, child: Text(n, style: type(14, 600, Hue.bad, 18)))),
    ],
    if (!brings) ...[if (!kIsWeb) const SizedBox(height: 20),
    Entry('Name', name, focus: names, error: noName, keyboard: TextInputType.name, hints: [make ? AutofillHints.newUsername : AutofillHints.username], enabled: !busy, onDone: passwords.requestFocus, onChanged: (_) { if (noName != null) setState(() => noName = null); }),
    const SizedBox(height: 20),
    Entry('Password', password, focus: passwords, error: seconds > 0 ? 'Too many tries. Wait ${seconds >= 60 ? '${seconds ~/ 60}:${'${seconds % 60}'.padLeft(2, '0')}' : '$seconds s'}' : noPassword, hidden: !shown, hints: [make ? AutofillHints.newPassword : AutofillHints.password],
      enabled: !busy, last: true, onDone: _go, onChanged: (_) { if (noPassword != null) setState(() => noPassword = null); },
      button: Round(shown ? 'eye_off' : 'eye', shown ? 'Hide the password' : 'Show the password', () => setState(() => shown = !shown), inner: 22, color: const Color(0x00000000)))],
    const SizedBox(height: 28),
    if (busy) const SizedBox(height: 58, child: Center(child: Turning()))
    else AnimatedOpacity(opacity: seconds > 0 ? .4 : 1, duration: const Duration(milliseconds: 150), child: primary(brings ? 'Connect' : make ? 'Create account' : 'Sign in', seconds > 0 ? null : _go, height: 58, size: 18)),
    const SizedBox(height: 30),
    if (!brings) Wrap(spacing: 12, runSpacing: 10, children: make ? [iconPill('right', 'Without an account', busy ? null : _without)] : [
      iconPill(Room.touch && !kIsWeb ? 'qr' : 'remote', kIsWeb ? 'Use another device' : Room.touch ? 'Scan a code' : 'Use my phone', busy ? null : () => _code(false)),
      iconPill('key', 'Type a code', busy ? null : () => _code(true)),
      if (kIsWeb) iconPill('open', 'Get the apps', () => Outside.open('${Uri.base.resolve('/get')}')),
    ]),
  ]);

  Widget _place() {
    final f = at, sub = f == null ? '' : f.new_ ? 'New, on this network' : 'On this network';
    final row = Row(children: [
      const Ic('server', size: 36), const SizedBox(width: 17),
      Expanded(child: f == null ? Text('Looking for your home', style: type(19, 600, Hue.soft)) : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(f.name.isEmpty ? f.address : f.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(19, 700)), Text(sub, style: type(15, 500, Hue.soft, 20))])),
      const SizedBox(width: 12),
      if (f == null) const Turning() else if (!make || found.length > 1) const Ic('down', size: 22, color: Hue.soft),
    ]);
    return Press(label: f == null ? 'Looking for your home. Type an address' : make && found.length < 2 ? '${f.name}, $sub' : '${f.name}, $sub. Choose another', radius: 14, onTap: busy || make && found.length < 2 ? null : _choose, child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 46), child: row));
  }
}

/// A smaller button with an icon before its words.
Widget iconPill(String icon, String text, VoidCallback? onTap) => Press(label: text, onTap: onTap, radius: 23, child: Container(
  constraints: const BoxConstraints(minHeight: 46), padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(23)),
  child: Row(mainAxisSize: MainAxisSize.min, children: [Ic(icon, size: 20), const SizedBox(width: 9), Flexible(child: Text(text, style: type(15, 600)))])));

/// The name and the password with which somebody signs in to the home: made, changed or, by the admin, removed.
class LoginEdit extends StatefulWidget {
  const LoginEdit(this.person, {super.key, this.had = ''});
  final Person person;

  /// The name of the login there is.
  final String had;
  @override
  State<LoginEdit> createState() => _LoginEditState();
}

class _LoginEditState extends State<LoginEdit> {
  late final name = TextEditingController(text: widget.had.isEmpty ? widget.person.name : widget.had);
  final first = TextEditingController(), again = TextEditingController();
  final a = FocusNode(), b = FocusNode();
  bool busy = false, shown = false;
  String? noName, noFirst, noAgain;
  @override
  void dispose() { for (final c in [name, first, again]) { c.dispose(); } a.dispose(); b.dispose(); super.dispose(); }

  Future<void> _do(Future<void> Function(Homes) what) async {
    setState(() { busy = true; noName = noFirst = noAgain = null; });
    try {
      await what(homeOf(LibraryOf.read(context)));
      TextInput.finishAutofillContext();
      if (mounted) Navigator.pop(context, true);
    } catch (e) {
      if (!mounted) return;
      final words = e is NoHome ? e.words : 'That did not work. Try again.';
      setState(() { busy = false; if (e is NoHome && e.code == 'name') { noName = words; } else if (e is NoHome && e.code == 'short') { noFirst = words; } else { noAgain = words; } });
    }
  }

  void _save() {
    if (busy) return;
    final n = name.text.trim(), p = first.text;
    setState(() {
      noName = n.isEmpty ? 'Type a name' : null;
      noFirst = p.characters.length < 6 ? 'At least 6 characters' : null;
      noAgain = noFirst == null && again.text != p ? 'The two are not the same' : null;
    });
    if (noName != null || noFirst != null || noAgain != null) return;
    _do((h) => h.setLogin(widget.person.id, n, p));
  }

  Future<void> _remove() async {
    if (await sure(context, 'Remove the password?', '${widget.person.name} can no longer sign in with a password. Devices that are in stay in.', 'Remove') && mounted) await _do((h) => h.removeLogin(widget.person.id));
  }

  @override
  Widget build(BuildContext context) => Plain(LibraryOf.of(context).me.id == widget.person.id ? 'Your password' : 'Password for ${widget.person.name}', children: [Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: AutofillGroup(child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Text('With it ${LibraryOf.of(context).me.id == widget.person.id ? 'you sign' : '${widget.person.name} signs'} in on any other device${homeOf(LibraryOf.of(context)).joined ? '' : ', once this one has a LectusPlay Home'}.', style: type(16, 500, Hue.soft, 23)), const SizedBox(height: 22),
    Entry('Name', name, error: noName, keyboard: TextInputType.name, hints: const [AutofillHints.username], enabled: !busy, onDone: a.requestFocus), const SizedBox(height: 18),
    Entry('New password', first, focus: a, error: noFirst, hidden: !shown, hints: const [AutofillHints.newPassword], enabled: !busy, onDone: b.requestFocus,
      button: Round(shown ? 'eye_off' : 'eye', shown ? 'Hide the password' : 'Show the password', () => setState(() => shown = !shown), inner: 22, color: const Color(0x00000000))), const SizedBox(height: 18),
    Entry('The same again', again, focus: b, error: noAgain, hidden: !shown, hints: const [AutofillHints.newPassword], enabled: !busy, last: true, onDone: _save), const SizedBox(height: 26),
    if (busy) const SizedBox(height: 56, child: Center(child: Turning())) else primary('Save', _save),
    if (widget.had.isNotEmpty && LibraryOf.of(context).me.admin) Quiet('Remove', busy ? null : _remove),
  ])))]);
}

/// The names of the logins by person, for the rows that lead to [LoginEdit]. Null while the home does not say them.
mixin LoginNames<T extends StatefulWidget> on State<T> {
  Map<String, String>? signs;
  Future<void> loadLogins() async {
    final home = homeOf(LibraryOf.read(context));
    try { final l = await home.logins(); if (mounted) setState(() => signs = {for (final x in l) x.who: x.name}); } catch (_) { /* no row while the home does not answer */ }
  }

  Future<void> editLogin(Person p) async {
    if (await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<bool>(builder: (_) => LoginEdit(p, had: signs?[p.id] ?? ''))) ?? false) await loadLogins();
  }
}
