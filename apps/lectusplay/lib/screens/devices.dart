import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/scheduler.dart' show SchedulerPhase;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../demo_home.dart';
import '../demo_care.dart';
import '../demo_library.dart';
import '../demo_rooms.dart' show DemoOthers;
import '../demo_shelf.dart';
import '../engine.dart' show deck;
import '../home_sync.dart';
import '../home.dart';
import '../links.dart';
import '../look.dart';
import '../notices.dart';
import '../outside.dart';
import '../parts.dart';
import '../rust/api/home.dart' show nearAddress, typedAddress;
import 'join_note.dart';
import 'login.dart' show LoginPage, iconPill;
import 'services.dart' show Dot, Line, Plain, Rule, Toggle, ago, primary, sure;
import 'sign_in.dart' show Entry, Turning;
import 'time_up.dart' show askAdmin;

/// The Home of this library, or a sample one.
Homes homeOf(Library lib) {
  if (lib is HomeHost) return (lib as HomeHost).home;
  final h = DemoHome.one;
  if (h.answers.isEmpty) { if (lib.people.length > 1) DemoOthers(h, [for (final p in lib.people.take(3)) p.id]); demoCare(h, lib.now, lib.people); demoLibrary(h, lib.now, lib.people); if (const bool.fromEnvironment('DEMO')) demoShelf(h, lib.now); }
  return h;
}

String _why(Object e) => e is NoHome ? e.words : 'That did not work. Try again.';
void _open(BuildContext context, Widget page) => Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => page));

/// In a browser everybody can go: then it asks for a name and a password again.
Future<void> signOut(BuildContext context) async {
  if (!await sure(context, 'Sign out?', 'This browser asks for a name and a password again.', 'Sign out') || !context.mounted) return;
  try { await homeOf(LibraryOf.read(context)).leave(); } catch (e) { if (context.mounted) say(context, _why(e)); }
}

/// "Your devices" as a page of its own.
class DevicesScreen extends StatelessWidget {
  const DevicesScreen({super.key});
  @override
  Widget build(BuildContext context) => const Plain('Your devices', children: [DevicesPane()]);
}

/// Everything about LectusPlay Home, without a title, to stand inside Settings. It is as wide as it may be, up to 760.
class DevicesPane extends StatelessWidget {
  const DevicesPane({super.key});
  @override
  Widget build(BuildContext context) {
    final home = homeOf(LibraryOf.of(context));
    return ListenableBuilder(listenable: Listenable.merge([home, HomeHere.one]), builder: (context, _) => home.joined ? _Joined(home) : _Alone(home));
  }
}

/// A card of this page: what it is, a line under it, and what can be done.
class _Choice extends StatelessWidget {
  const _Choice(this.icon, this.name, this.words, this.end, {this.bad = false, this.toggle = false});
  final String icon, name, words;
  final Widget end;
  final bool bad, toggle;
  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, box) {
    final narrow = box.maxWidth < 440, text = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(name, style: type(narrow ? 18 : 20, 700)), const SizedBox(height: 2), Text(words, style: type(15, 500, bad ? Hue.bad : Hue.soft, 20)), if (narrow && !toggle) ...[const SizedBox(height: 14), end]]);
    return Container(padding: EdgeInsets.all(narrow ? 18 : 24), decoration: BoxDecoration(color: const Color(0xFF131313), borderRadius: BorderRadius.circular(22)), child: Row(
      crossAxisAlignment: narrow && !toggle ? CrossAxisAlignment.start : CrossAxisAlignment.center, children: [Ic(icon, size: narrow ? 28 : 34), SizedBox(width: narrow ? 16 : 20), Expanded(child: text), if (!narrow || toggle) ...[const SizedBox(width: 16), end]]));
  });
}

/// "Use this computer as the home", or this phone or tablet. This device joins it like any other.
class _ThisOne extends StatelessWidget {
  const _ThisOne(this.home);
  final Homes home;

  Future<void> _turn(BuildContext context) async {
    final here = HomeHere.one;
    if (here.on) {
      if (!await sure(context, 'Stop being the home?', 'Every device keeps what it has, but they no longer stay in step.', 'Stop')) return;
      try { if (home.joined) await home.leave(); await here.stop(); } catch (e) { if (context.mounted) say(context, _why(e)); }
      return;
    }
    try {
      await here.start();
      if (!here.on || home.joined) return;
      // Nobody can sign in on another device before there is an account: one that is kept here goes along, otherwise it is made now.
      if (home.account == null) {
        final f = await home.at(here.own);
        if (f.new_ && context.mounted) await Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => LoginPage(here: true, found: [f])));
      }
      if (here.on && !home.joined) await home.join(here.own);
    } catch (e) { if (context.mounted) say(context, _why(e)); }
  }

  @override
  Widget build(BuildContext context) {
    final here = HomeHere.one, it = here.it, name = here.on ? 'This $it is the home' : 'Use this $it as the home';
    // Where it is no computer, something better is said before it is switched on.
    final how = switch (it) {
      'computer' => here.on ? 'The others stay in step while it is open' : 'The others stay in step while LectusPlay is open here',
      'phone' || 'tablet' => 'It goes on in the background and uses battery${here.on ? '' : '. A computer or a TV that stays on is better'}',
      _ => 'It works while LectusPlay is open on this $it${here.on ? '' : '. A computer or a TV that stays on is better'}',
    };
    return _Choice(it == 'computer' ? 'desktop' : 'phone', name, here.why.isNotEmpty ? here.why : here.on ? '${here.address.split(':').first}. $how' : how, bad: here.why.isNotEmpty, toggle: true,
      here.busy || home.busy && !here.on ? const SizedBox(width: 52, height: 32, child: Center(child: Turning())) : Semantics(toggled: here.on, child: Press(label: '$name, ${here.on ? 'on' : 'off'}', radius: 18, onTap: () => _turn(context), child: Toggle(here.on))));
  }
}

/// There is no home yet: sign in to one that was found, let this computer be it, or put it on a server.
class _Alone extends StatefulWidget {
  const _Alone(this.home);
  final Homes home;
  @override
  State<_Alone> createState() => _AloneState();
}

class _AloneState extends State<_Alone> {
  StreamSubscription<Looking>? _sub;
  List<FoundHome> found = const [];
  bool over = false;

  @override
  void initState() { super.initState(); WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _look(); }); }
  @override
  void dispose() { if (_sub != null) { _sub!.cancel(); widget.home.stopFinding(); } super.dispose(); }

  void _look() {
    void end() { _sub = null; if (mounted) setState(() => over = true); }
    _sub = widget.home.find().listen((l) { if (l.found case final f? when mounted) setState(() => found = [...found, f]); }, onError: (_) => end(), onDone: end);
  }

  @override
  Widget build(BuildContext context) {
    final f = found.firstOrNull, words = widget.home.removed ? 'This device was removed. What it had is still here' : f == null ? over ? 'Not found in this network' : 'Looking in this network' : '${f.new_ ? 'New, at' : 'Found at'} ${f.address}';
    return ListenableBuilder(listenable: HomeHere.one, builder: (context, _) => Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(spacing: 14, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      _Choice('server', f == null || f.name.isEmpty ? 'LectusPlay Home' : f.name, words, primary(f != null && f.new_ ? 'Start' : 'Sign in', () => _open(context, LoginPage(found: found)), height: 46, size: 15)),
      if (HomeHere.one.there) _ThisOne(widget.home),
      _Choice('disk', 'Put it on a server', 'Windows, Mac, Linux, NAS or Docker', iconPill('right', 'How', () => _open(context, const ServerPage()))),
    ])));
  }
}

/// Three short ways to have the home on a computer that is always on.
class ServerPage extends StatelessWidget {
  const ServerPage({super.key});
  static const _site = 'https://github.com/anasdorbani/lectusplay';
  static const docker = 'docker run -d --name lectusplay-home --network host --restart unless-stopped -v lectusplay-home:/data ghcr.io/anasdorbani/lectusplay-home';
  static const programs = [('Windows', 'windows', 'windows.exe'), ('Mac', 'apple', 'macos'), ('Linux', 'linux', 'linux-x64'), ('Raspberry Pi', 'raspberrypi', 'linux-arm64')];

  Future<void> _web(BuildContext context, String url) async { if (!await Outside.open(url) && context.mounted) say(context, 'No browser could be opened.'); }

  @override
  Widget build(BuildContext context) {
    Widget card(String title, String words, Widget child) => Container(padding: const EdgeInsets.all(22), decoration: BoxDecoration(color: const Color(0xFF131313), borderRadius: BorderRadius.circular(22)), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(title, style: type(20, 700)), const SizedBox(height: 2), Text(words, style: type(15, 500, Hue.soft, 20)), const SizedBox(height: 16), child]));
    return Plain('Put it on a server', children: [Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(spacing: 14, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      card('Docker', 'One line, on a server or a NAS', Container(padding: const EdgeInsets.fromLTRB(16, 6, 6, 6), decoration: BoxDecoration(color: Hue.field, borderRadius: BorderRadius.circular(14)), child: Row(children: [
        Expanded(child: SelectableText(docker, style: type(14, 500, Hue.bright, 20))), const SizedBox(width: 8),
        Round('copy', 'Copy', () { Clipboard.setData(const ClipboardData(text: docker)); say(context, 'Copied'); }, inner: 20, color: const Color(0x00000000)),
      ]))),
      card('A program', 'Run it once with “install”, and it starts with the computer', Wrap(spacing: 10, runSpacing: 10, children: [for (final (name, icon, file) in programs) iconPill(icon, name, () => _web(context, '$_site/releases/latest/download/lectusplay-home-$file'))])),
      card('The guide', 'Step by step, with films from your own folder', iconPill('open', 'Open the guide', () => _web(context, '$_site/blob/main/apps/home/README.md'))),
    ]))]);
  }
}

class _Joined extends StatefulWidget {
  const _Joined(this.home);
  final Homes home;
  @override
  State<_Joined> createState() => _JoinedState();
}

class _JoinedState extends State<_Joined> {
  List<HomeDeviceOut> devices = const [];
  HomeCodeOut? code;
  List<bool> squares = const [];
  bool digits = false;
  DateTime made = DateTime(0);
  late final Timer again;
  Homes get home => widget.home;

  @override
  void initState() { super.initState(); _look(); again = Timer.periodic(const Duration(seconds: 5), (_) => _look()); }
  @override
  void dispose() { again.cancel(); super.dispose(); }

  /// A browser that opens the address of this Home gets the whole app. Not when the Home is a phone or a TV.
  bool shows = false;

  Future<void> _look() async {
    try {
      final l = await home.devices();
      // The code is good for five minutes and for one device.
      final fresh = home.admin && (code == null || l.length > devices.length || DateTime.now().difference(made) > const Duration(minutes: 4, seconds: 30));
      if (fresh && mounted) { made = DateTime.now(); code = await home.code(); squares = home.squares(code!.link); }
      if (mounted) setState(() => devices = l);
      final p = _page;
      if (p.isNotEmpty && !shows) { final f = await home.at(p); if (mounted && f.web) setState(() => shows = true); }
    } catch (_) { if (mounted && (code != null || devices.isEmpty)) setState(() => code = null); }
  }

  Future<void> _sync() async {
    try { await home.sync(); await _look(); } catch (e) { if (mounted) say(context, _why(e)); }
  }

  String get _state {
    final n = home.waiting;
    if (home.away) return '${home.address}. It does not answer now${n == 0 ? '' : ', ${n == 1 ? '1 change waits' : '$n changes wait'}'}';
    final s = home.same;
    return s == null ? home.address : '${home.address}. Up to date ${_since(DateTime.now().difference(s))}';
  }

  /// Home's own page, where any browser finds it: never the address this device has for itself.
  String get _page {
    final a = HomeHere.one.on ? HomeHere.one.address : home.address;
    return kIsWeb || a.isEmpty || a.startsWith('127.') ? '' : a.contains(':') ? a : '$a:${Homes.usualPort}';
  }

  static String _since(Duration d) => d.inMinutes < 1 ? 'a moment ago' : ago(d).toLowerCase();

  Widget _device(HomeDeviceOut d) {
    final away = DateTime.now().difference(DateTime.fromMillisecondsSinceEpoch(d.seen.toInt())), when = d.this_ ? 'This one' : away.inSeconds < 60 ? 'Now' : ago(away);
    return Line(deviceIcon(d.kind), d.name, value: when, end: Dot(d.this_ || away.inMinutes < 15 ? Health.good : Health.unknown), onTap: d.this_ || !home.admin ? null : () async {
      if (!await sure(context, 'Remove ${d.name}?', d.kind == 'browser' ? 'It has to sign in again.' : 'It keeps what it has, but nothing new comes to it.', 'Remove')) return;
      try { await home.letGo(d.id); await _look(); } catch (e) { if (mounted) say(context, _why(e)); }
    });
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, box) {
    final wide = box.maxWidth >= 560;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (HomeHere.one.on) Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: _ThisOne(home))
      else Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Row(children: [
        const Ic('server', size: 40), const SizedBox(width: 18),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(home.name, style: type(20, 700)), Text(_state, style: type(15, 500, home.away ? Hue.wait : Hue.soft, 20))])),
        const SizedBox(width: 12),
        home.busy ? const SizedBox(width: 46, height: 46, child: Center(child: Turning())) : Round('reload', 'Bring everything up to date now', _sync, size: 46),
      ])),
      const SizedBox(height: 26),
      if (shows && _page.isNotEmpty) Padding(padding: const EdgeInsets.fromLTRB(20, 0, 20, 14), child: _Choice('globe', 'http://$_page', 'LectusPlay, in any browser',
        iconPill('right', 'Open in a browser', () async { if (!await Outside.open('http://$_page') && context.mounted) say(context, 'No browser could be opened.'); }))),
      Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(children: [
        if (home.admin) for (final g in home.guests) Line(deviceIcon(g.kind), 'Let ${g.name} in?', value: g.digits, onTap: () => HomeFront.ask?.call(g)),
        for (final d in devices) _device(d),
        const _Tells(),
      ])),
      const SizedBox(height: 18),
      if (!home.admin) Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Text('Only the admin adds devices and changes what is shared', style: type(16, 500, Hue.soft, 22)))
      else if (code case final c?) Padding(padding: EdgeInsets.symmetric(horizontal: wide ? 0 : 20), child: _add(c, wide)),
      const SizedBox(height: 18),
      // A browser has nothing of its own that it could keep to itself.
      if (home.admin && !kIsWeb) Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(spacing: 2, children: [
        for (final (what, name, icon) in Homes.kinds) () {
          final on = !home.off.contains(what);
          return Line(icon, name, said: '$name, ${on ? 'on' : 'off'}', end: Toggle(on), onTap: () => home.takesPart(what, !on));
        }(),
      ])),
      if (home.admin && !HomeHere.one.on && !kIsWeb) const Rule(14, 14),
      if (home.admin && !HomeHere.one.on && !kIsWeb) Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Line('unplug', 'Leave', onTap: () async {
        if (await sure(context, 'Leave ${home.name}?', 'What is on this device stays here. Its changes no longer go to the others.', 'Leave')) unawaited(home.leave());
      })),
    ]);
  });

  Widget _add(HomeCodeOut c, bool wide) {
    final spoken = c.digits.split('').join(' '), text = Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: digits ? [
      Semantics(label: spoken, excludeSemantics: true, child: FittedBox(child: Text('${c.digits.substring(0, 3)} ${c.digits.substring(3)}', style: type(44, 700, const Color(0xFFFFFFFF), 52, 5)))), const SizedBox(height: 6),
      Text('Type this on the new device within 5 minutes', style: type(16, 500, Hue.soft, 22)),
    ] : [
      if (HomeHere.one.on && HomeHere.one.address.isNotEmpty) ...[
        Text('Add a device', style: type(20, 700)), const SizedBox(height: 8),
        Text('Point a phone here, or open this on it', style: type(16, 500, Hue.soft, 22)), const SizedBox(height: 8),
        FittedBox(fit: BoxFit.scaleDown, child: SelectableText(HomeHere.one.address, style: type(24, 700))), const SizedBox(height: 14),
      ] else ...[
        Text('Add a phone or tablet', style: type(20, 700)), const SizedBox(height: 6),
        Text('Point its camera here', style: type(16, 500, Hue.soft, 22)), const SizedBox(height: 18),
      ],
      Pill('Type a code', () => setState(() => digits = true)),
    ]);
    return Container(padding: const EdgeInsets.all(22), decoration: BoxDecoration(color: const Color(0xFF131313), borderRadius: BorderRadius.circular(22)), child: wide
      ? Row(children: [QrPicture(squares, 168), const SizedBox(width: 28), Expanded(child: text)])
      : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [QrPicture(squares, 168), const SizedBox(height: 20), text]));
  }
}

/// The switch for the banner and for the notifications of the system.
class _Tells extends StatelessWidget {
  const _Tells();
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), on = HomeFront.tells(lib);
    return Line('bell', 'Notifications', said: 'Notifications, ${on ? 'on' : 'off'}', end: Toggle(on), onTap: () async {
      lib.choose('notify', on ? 'Off' : 'On');
      final n = Notices.one;
      if (!on && n.there && !await n.allow() && context.mounted) say(context, 'They show while LectusPlay is open. For more, allow notifications for it in the settings of this device.');
    });
  }
}

/// A QR code on white, its three corners round.
class QrPicture extends StatelessWidget {
  const QrPicture(this.squares, this.size, {super.key});
  final List<bool> squares;
  final double size;
  @override
  Widget build(BuildContext context) => Semantics(image: true, label: 'QR code for the camera of a phone', child: Container(
    width: size, height: size, padding: EdgeInsets.all(size * .077), decoration: BoxDecoration(color: const Color(0xFFFFFFFF), borderRadius: BorderRadius.circular(size * .09)),
    child: CustomPaint(painter: _Qr(squares))));
}

class _Qr extends CustomPainter {
  const _Qr(this.l);
  final List<bool> l;
  @override
  void paint(Canvas canvas, Size size) {
    final n = sqrt(l.length).round();
    if (n < 21) return;
    final k = size.width / n, dark = Paint()..color = Hue.ink..isAntiAlias = false;
    bool eye(int x, int y) => y < 7 && (x < 7 || x >= n - 7) || y >= n - 7 && x < 7;
    for (var y = 0; y < n; y++) {
      for (var x = 0; x < n; x++) {
        if (!l[y * n + x] || eye(x, y)) continue;
        final from = x;
        while (x + 1 < n && l[y * n + x + 1] && !eye(x + 1, y)) { x++; }
        canvas.drawRect(Rect.fromLTRB(from * k, y * k, (x + 1) * k, (y + 1) * k), dark);
      }
    }
    final round = Paint()..color = Hue.ink, white = Paint()..color = const Color(0xFFFFFFFF);
    for (final (x, y) in [(0, 0), (n - 7, 0), (0, n - 7)]) {
      RRect ring(double by, double r) => RRect.fromRectAndRadius(Rect.fromLTWH((x + by) * k, (y + by) * k, (7 - 2 * by) * k, (7 - 2 * by) * k), Radius.circular(r * k));
      canvas..drawRRect(ring(0, 2), round)..drawRRect(ring(1, 1.3), white)..drawRRect(ring(2, .8), round);
    }
  }

  @override
  bool shouldRepaint(_Qr old) => old.l != l;
}

enum _Step { looking, asking, typing, joining, done }

/// "From another device": finds LectusPlay Home, joins without typing, and calls [onDone] once people, services, lists and progress are here (people came first, then services).
/// A page of its own with everything it needs; without [onDone] it closes itself.
class JoinHome extends StatefulWidget {
  const JoinHome({super.key, this.onDone, this.onNew, this.at, this.code = false});

  /// The home is new and no account is kept here: one is made first, on the [LoginPage] this came from or on one of its own.
  final ValueChanged<FoundHome>? onNew;
  final VoidCallback? onDone;

  /// The home, when it is known already; with [code] its code is typed at once.
  final FoundHome? at;
  final bool code;
  @override
  State<JoinHome> createState() => _JoinState();
}

class _JoinState extends State<JoinHome> {
  late final Homes home = homeOf(LibraryOf.read(context));
  final address = TextEditingController(), digits = TextEditingController();
  final field = FocusNode();
  StreamSubscription<Looking>? _sub;
  var step = _Step.looking;
  double part = 0;
  bool over = false, typing = false, first = false;
  List<FoundHome> found = const [];
  FoundHome? at;
  AskedOut? asked;
  List<bool> squares = const [];
  String? wrong;

  /// A question that was put later than this one makes its answer mean nothing.
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final f = widget.at;
      if (f == null) { _look(); } else if (widget.code) { setState(() { at = f; step = _Step.typing; }); WidgetsBinding.instance.addPostFrameCallback((_) => field.requestFocus()); } else { _choose(f); }
    });
  }

  @override
  void dispose() { _sub?.cancel(); home..stopFinding()..stopAsking(); address.dispose(); digits.dispose(); field.dispose(); super.dispose(); }

  void _look() {
    _sub?.cancel();
    setState(() { step = _Step.looking; part = 0; over = false; found = const []; wrong = null; });
    _sub = home.find().listen((l) {
      if (!mounted) return;
      setState(() { if (l.all > 0) part = l.done / l.all; if (l.found case final f?) found = [...found, f]; });
    }, onError: (_) => _looked(), onDone: _looked);
  }

  void _looked() {
    if (!mounted || step != _Step.looking) return;
    setState(() { over = true; part = 1; typing = typing || found.isEmpty; });
    // The first device sends its logins there, so somebody presses for that.
    if (found.length == 1 && !found.single.new_ && !typing) _choose(found.single);
  }

  Future<void> _typed() async {
    final a = home is DemoHome ? address.text : typedAddress(typed: address.text);
    if (a == null || a.isEmpty) { setState(() => wrong = 'This is not an address. It looks like 192.168.1.20'); return; }
    unawaited(_choose(FoundHome(address: a, id: '', name: '', new_: false)));
  }

  Future<void> _choose(FoundHome f) async {
    home.stopFinding();
    setState(() { at = f; wrong = null; asked = null; });
    if (f.new_) return _new(f);
    final turn = ++_turn;
    setState(() => step = _Step.asking);
    try {
      final q = await home.ask(f.address);
      if (!mounted || turn != _turn) return;
      setState(() { asked = q; squares = home.squares(q.link); });
      await home.letIn(q);
      if (mounted && turn == _turn) _done();
    } catch (e) {
      if (!mounted || turn != _turn || step == _Step.done || step == _Step.joining) return;
      if (e is NoHome && e.code == 'new') return _new(f);
      // Too many ask, or nobody answered: digits still work.
      setState(() { wrong = _why(e); if (e is NoHome && const {'away', 'other'}.contains(e.code)) { step = _Step.looking; over = typing = true; } });
    }
  }

  void _new(FoundHome f) {
    if (home.account != null) { digits.clear(); _join(); return; } // it goes along
    final to = FoundHome(address: f.address, id: f.id, name: f.name, new_: true);
    widget.onNew != null ? widget.onNew!(to) : Navigator.of(context).pushReplacement(MaterialPageRoute<void>(builder: (_) => LoginPage(found: [to])));
  }

  Future<void> _join() async {
    final code = digits.text.replaceAll(RegExp(r'\D'), ''), from = step, turn = ++_turn;
    FocusScope.of(context).unfocus();
    setState(() { step = _Step.joining; wrong = null; });
    try {
      if (code.isNotEmpty) {
        // Nobody can have a code of a home where nobody is.
        final f = await home.at(at!.address);
        if (!mounted) return;
        if (f.new_) return _new(f);
      }
      await home.join(at!.address, code: code);
      home.stopAsking();
      if (mounted) _done(first: at!.new_);
    } catch (e) {
      if (!mounted || turn != _turn) return;
      setState(() { step = from == _Step.typing ? from : _Step.looking; over = true; wrong = _why(e); digits.clear(); });
      if (step == _Step.typing) field.requestFocus();
    }
  }

  void _done({bool first = false}) => setState(() { step = _Step.done; this.first = first; });
  void _close() => widget.onDone == null ? Navigator.of(context).maybePop() : widget.onDone!();

  void _back() {
    if (step == _Step.typing && asked != null && wrong == null) { setState(() => step = _Step.asking); } else { Navigator.of(context).maybePop(); }
  }

  // ---- what it looks like

  @override
  Widget build(BuildContext context) {
    final s = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), wide = s.width >= 900 && s.width > s.height, scans = Room.touch, light = Color.lerp(Hue.tile, const Color(0xFF000000), .3)!;
    final k = wide ? (s.height / 810).clamp(.7, 1.3) : 1.0, title = wide ? 54.0 * k : 34.0;
    final body = switch (step) { _Step.looking => _looking(title), _Step.asking => _asking(title, scans && !wide), _Step.typing => _code(title), _Step.joining => _wait(title), _Step.done => _in(title) };
    final picture = step == _Step.asking && (wide || !scans);
    final text = ConstrainedBox(constraints: BoxConstraints(maxWidth: wide ? 620 * k : 520), child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: body));
    final code = picture ? AnimatedOpacity(opacity: squares.isEmpty ? 0 : 1, duration: const Duration(milliseconds: 220), child: QrPicture(squares, wide ? 360 * k : min(260, s.width - 80))) : null;
    return Scaffold(backgroundColor: const Color(0xFF000000), body: Stack(fit: StackFit.expand, children: [
      RepaintBoundary(child: DecoratedBox(decoration: BoxDecoration(gradient: RadialGradient(center: Alignment(wide ? .36 : .7, -1), radius: 1.05, colors: [for (final a in const [1.0, .95, .5, .12, 0.0]) light.withValues(alpha: a)], stops: const [0, .38, .62, .84, 1])))),
      Center(child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(28 + pad.left, pad.top + 76, 28 + pad.right, pad.bottom + 32),
        child: wide && code != null ? Row(mainAxisAlignment: MainAxisAlignment.center, children: [code, SizedBox(width: 100 * k), Flexible(child: text)])
          : Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [if (code != null) ...[Center(child: code), const SizedBox(height: 32)], text]))),
      if (step != _Step.done && step != _Step.joining && Navigator.of(context).canPop()) Positioned(left: 20 + pad.left, top: max(pad.top, 20) + 4, child: Round('left', 'Back', _back)),
    ]));
  }

  Widget _title(String s, double size) => Semantics(header: true, child: Text(s, style: type(size, 700, const Color(0xFFFFFFFF), (size * 1.16).roundToDouble(), -.5)));
  Widget _words(String s) => Text(s, style: type(19, 500, Hue.bright, 27));
  Widget _bad() => wrong == null ? const SizedBox() : Padding(padding: const EdgeInsets.only(top: 14), child: Semantics(liveRegion: true, child: Text(wrong!, style: type(16, 600, Hue.bad, 22))));

  List<Widget> _looking(double size) => [
    _title(!over ? 'Looking for your home' : found.isEmpty ? 'Nothing found by itself' : 'Found', size), const SizedBox(height: 14),
    _words(!over ? 'LectusPlay Home is on a computer in this network' : found.isEmpty ? 'Is LectusPlay Home running, and is this device on the same Wi-Fi?' : found.any((f) => f.new_) ? 'This is the first device. Its services, lists and progress go there.' : 'Choose where to join'),
    const SizedBox(height: 26),
    if (!over) Semantics(label: 'Looking, ${(part * 100).round()} percent', child: SizedBox(width: 320, child: Far(part, height: 4, color: const Color(0xFFFFFFFF)))),
    for (final f in found) Padding(padding: const EdgeInsets.only(top: 14), child: Press(label: '${f.name}, ${f.address}', radius: 20, onTap: () => _choose(f), child: Container(
      constraints: const BoxConstraints(maxWidth: 460), padding: const EdgeInsets.fromLTRB(20, 16, 20, 16), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(20)),
      child: Row(children: [
        const Ic('server', size: 30), const SizedBox(width: 16),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(f.name, style: type(18, 700)), Text(f.address, style: type(15, 500, Hue.soft))])),
        Text('Join', style: type(16, 700)),
      ])))),
    if (typing) Padding(padding: const EdgeInsets.only(top: 4), child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 460), child: Entry('Its address', address, error: wrong, keyboard: TextInputType.url, last: true, onDone: _typed, button: Round('right', 'Join', _typed, color: Hue.purple)))) else _bad(),
    const SizedBox(height: 26),
    Wrap(spacing: 12, runSpacing: 12, children: [if (over) Pill('Look again', _look), if (!typing) Pill('Type an address', () => setState(() => typing = true))]),
  ];

  List<Widget> _asking(double size, bool scans) => [
    _title(scans ? 'Let it in from another device' : 'Scan with your phone', size), const SizedBox(height: 18),
    _words(scans ? 'Press “Let it in” on any device where LectusPlay is open' : 'Or press “Let it in” on any device where LectusPlay is open'), const SizedBox(height: 34),
    if (asked case final q?) MergeSemantics(child: Row(mainAxisSize: MainAxisSize.min, children: [Text(q.digits, style: type(60, 700, const Color(0xFFFFFFFF), 66)), const SizedBox(width: 22), Flexible(child: Text('This number shows there too', style: type(18, 500, Hue.soft, 24)))]))
    else if (wrong == null) const SizedBox(height: 66, child: Align(alignment: Alignment.centerLeft, child: Turning())),
    if (scans && asked != null && !kIsWeb) Padding(padding: const EdgeInsets.only(top: 22), child: Text('Or open Settings, Your devices there, and point the camera of this one at the code', style: type(16, 500, Hue.soft, 23))),
    _bad(),
    const SizedBox(height: 34),
    Wrap(spacing: 12, runSpacing: 12, children: [if (wrong != null) Pill('Ask again', () => _choose(at!)), Pill('Type a code', () { setState(() { step = _Step.typing; wrong = null; }); WidgetsBinding.instance.addPostFrameCallback((_) => field.requestFocus()); })]),
  ];

  List<Widget> _code(double size) => [
    _title('Type the code', size), const SizedBox(height: 14),
    _words('A device that has joined shows it: Settings, Your devices, Type a code'), const SizedBox(height: 28),
    ConstrainedBox(constraints: const BoxConstraints(maxWidth: 360), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Container(
        height: 84, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(20)), foregroundDecoration: BoxDecoration(borderRadius: BorderRadius.circular(20), border: Border.all(width: 2, color: wrong == null ? Hue.lilac : Hue.bad)),
        child: Semantics(label: 'Code, six digits', child: TextField(
          controller: digits, focusNode: field, textAlign: TextAlign.center, keyboardType: TextInputType.number, autofillHints: const [AutofillHints.oneTimeCode], style: type(42, 700, const Color(0xFFFFFFFF), 52, 5),
          inputFormatters: [FilteringTextInputFormatter.digitsOnly, LengthLimitingTextInputFormatter(6)], decoration: const InputDecoration.collapsed(hintText: null),
          onChanged: (v) { if (v.length == 6) { _join(); } else if (wrong != null) { setState(() => wrong = null); } }))),
      _bad(),
    ])),
  ];

  List<Widget> _wait(double size) => [_title('Joining', size), const SizedBox(height: 18), _words('Your people, lists and progress are on their way'), const SizedBox(height: 26), const Turning()];

  List<Widget> _in(double size) => [
    Transform.translate(offset: const Offset(-9, 0), child: const Ic('check', size: 56)), const SizedBox(height: 18),
    _title('You’re in', size), const SizedBox(height: 14),
    _words(first ? 'Now join on your other devices, and all of them stay together' : 'Your people, lists and progress are here'), const SizedBox(height: 30),
    primary(widget.onDone == null ? 'Done' : 'Start watching', _close),
  ];
}

// ---- questions that can come up anywhere

/// A card from below on phones, in the middle on bigger screens.
Future<T?> _card<T>(BuildContext context, WidgetBuilder child) {
  final big = Room.of(context).big;
  return showGeneralDialog<T>(
    context: context, barrierDismissible: true, barrierLabel: 'Close', barrierColor: const Color(0xB3000000), transitionDuration: const Duration(milliseconds: 240),
    pageBuilder: (c, _, _) => SafeArea(minimum: const EdgeInsets.all(12), child: Align(alignment: big ? Alignment.center : Alignment.bottomCenter, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 420), child: Material(
      color: Hue.sheet, borderRadius: BorderRadius.circular(34), clipBehavior: Clip.antiAlias, child: SingleChildScrollView(padding: const EdgeInsets.all(24), child: child(c)))))),
    transitionBuilder: (c, a, _, child) {
      final t = CurvedAnimation(parent: a, curve: const Cubic(.22, .8, .24, 1), reverseCurve: Curves.easeIn);
      if (MediaQuery.disableAnimationsOf(c)) return FadeTransition(opacity: a, child: child);
      return FadeTransition(opacity: a, child: big ? ScaleTransition(scale: Tween(begin: .96, end: 1.0).animate(t), child: child) : SlideTransition(position: Tween(begin: const Offset(0, .25), end: Offset.zero).animate(t), child: child));
    });
}

Widget _second(String text, VoidCallback onTap) => Press(label: text, onTap: onTap, radius: 28, child: Container(height: 56, alignment: Alignment.center, decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(28)), child: Text(text, style: type(17, 600))));
Widget _sheet(String icon, String title, String words, {String number = '', required List<Widget> buttons}) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
  const SizedBox(height: 8), Center(child: Ic(icon, size: 52)), const SizedBox(height: 14),
  Semantics(header: true, child: Text(title, textAlign: TextAlign.center, style: type(26, 700, const Color(0xFFFFFFFF), 32))),
  if (number.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 14), child: Text(number, textAlign: TextAlign.center, style: type(46, 700, const Color(0xFFFFFFFF), 54))),
  const SizedBox(height: 10), Text(words, textAlign: TextAlign.center, style: type(16, 500, Hue.soft, 22)), const SizedBox(height: 24),
  for (final (i, b) in buttons.indexed) ...[if (i > 0) const SizedBox(height: 10), b],
]);

/// Lies over the pages of the app: keeps this device together with the others while it is in front, says in a banner who wants to join and who has, and opens links from a phone's camera.
/// While the app is behind something else the system says it, where it can ([Notices]).
class HomeFront extends StatefulWidget {
  const HomeFront(this.pages, {super.key});
  final GlobalKey<NavigatorState> pages;

  /// Asks about one of those who want in, as a card.
  static void Function(GuestOut)? ask;
  static bool tells(Library lib) => lib.choice('notify', 'On') == 'On';
  @override
  State<HomeFront> createState() => _FrontState();
}

class _FrontState extends State<HomeFront> {
  late final Library lib = LibraryOf.read(context);
  Homes? home;
  late final AppLifecycleListener life;
  StreamSubscription<CameOut>? _came;

  /// The one in the banner, those that were put away or answered, and those the system was told about.
  GuestOut? now;
  final put = <String>{}, told = <String>{};

  /// Who has just joined, one after the other.
  final came = <CameOut>[];
  Timer? _next, _film;

  /// The one that a card asks about now.
  String asks = '';
  NavigatorState? get _pages => widget.pages.currentState;
  bool get _tells => HomeFront.tells(lib);
  static bool get _front => WidgetsBinding.instance.lifecycleState != AppLifecycleState.paused;

  /// Another window, or another app, has the attention.
  static bool get _behind => !const {null, AppLifecycleState.resumed}.contains(WidgetsBinding.instance.lifecycleState);

  @override
  void initState() {
    super.initState();
    life = AppLifecycleListener(
      onResume: () { home?.front(true); Notices.one.look(); _guests(); },
      onPause: () => home?.front(false, listens: _tells && Notices.one.allowed),
      onHide: () { if (kIsWeb) scheduleMicrotask(() => home?.hurry()); },
      onInactive: _guests);
    if (lib case final HomeHost h) {
      home = h.home..addListener(_guests);
      _came = h.home.came.listen(_joined);
      lib.addListener(_guests); // somebody else may watch now
      HomeFront.ask = _ask;
      WidgetsBinding.instance.addPostFrameCallback((_) { if (!mounted) return; h.home.front(true); Links.listen(_link); Notices.one.listen(_pressed); _guests(); });
    }
  }

  @override
  void dispose() {
    life.dispose(); _next?.cancel(); _film?.cancel(); _came?.cancel();
    if (home case final h?) { h..removeListener(_guests)..front(false); lib.removeListener(_guests); Links.listen(null); Notices.one.listen(null); if (HomeFront.ask == _ask) HomeFront.ask = null; }
    super.dispose();
  }

  void _guests() {
    final home = this.home;
    if (!mounted || home == null) return;
    final l = home.guests, open = {for (final g in l) g.ask};
    if (asks.isNotEmpty && !open.contains(asks) && !_mine) _shut?.call();
    for (final a in told.difference(open)) { Notices.one.over(a); }
    told.retainAll(open);
    final want = !home.admin || !_tells || !home.joined ? null : l.where((g) => g.ask != asks && !put.contains(g.ask)).firstOrNull;
    if (want?.ask != now?.ask) {
      _film?.cancel();
      // Over a film it does not stay for minutes. The question is still in Your devices.
      if (want != null) _film = Timer.periodic(const Duration(seconds: 20), (t) { if (deck.engine?.playing ?? false) { t.cancel(); _away(want.ask); } });
      // It can come in the middle of drawing.
      now = want; _draw();
      if (kIsWeb) SystemChrome.setApplicationSwitcherDescription(ApplicationSwitcherDescription(label: want == null ? 'LectusPlay' : '(1) ${want.name} wants to join', primaryColor: Hue.tile.toARGB32()));
    }
    if (!_behind || !home.admin || !_tells) return;
    for (final g in l) { if (!put.contains(g.ask) && told.add(g.ask)) Notices.one.wants(g, 'Its number is ${g.digits}. The same number is on ${deviceWhere(g.kind)}'); }
  }

  void _draw() => WidgetsBinding.instance.schedulerPhase == SchedulerPhase.persistentCallbacks ? WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) setState(() {}); }) : setState(() {});
  void _away(String ask) { put.add(ask); _guests(); }

  /// Names that were said here a moment ago, when this device let them in.
  final _said = <String, DateTime>{};
  void _joined(CameOut c) {
    if (!_tells) return;
    final t = DateTime.now();
    _said.removeWhere((_, at) => t.difference(at).inSeconds > 30);
    if (_said.remove(c.name) != null) return;
    if (_behind) Notices.one.joined(c.name);
    if (!_front) return; // nobody wants to read it later
    came.add(c); _draw(); _next ??= Timer(_long, _then);
  }
  static const _long = Duration(seconds: 4);
  void _then() { _next = null; if (came.isNotEmpty) came.removeAt(0); if (came.isNotEmpty) _next = Timer(_long, _then); if (mounted) setState(() {}); }

  /// Somebody pressed a notification of the system. The app may have been started by it, so the question may not be here yet.
  Future<void> _pressed(String ask, bool? ok) async {
    told.remove(ask); put.remove(ask);
    Notices.one.over(ask);
    if (ok == null) return _guests();
    if (!home!.joined || !home!.admin) return;
    try { await _answer(home!.guests.where((g) => g.ask == ask).firstOrNull ?? await home!.guest(ask), ok); } catch (e) { _say(e is NoHome && e.code == 'refused' ? 'This question is over' : _why(e)); }
  }

  /// [sure]: the admin's PIN was typed for this. True when it was answered.
  Future<bool> _answer(GuestOut g, bool ok, {bool sure = false}) async {
    put.add(g.ask); _guests();
    final c = _pages?.context;
    if (ok && !sure && !(c != null && c.mounted && await askAdmin(c))) { put.remove(g.ask); if (mounted) _guests(); return false; }
    Notices.one.over(g.ask);
    try {
      await home!.answer(g, ok);
      if (!ok) return true;
      if (!_tells) { _say('${g.name} is connected'); return true; }
      _joined(CameOut(name: g.name, kind: g.kind));
      _said[g.name] = DateTime.now();
      // Now it is clear what they are for.
      if (Notices.one.there && !Notices.one.allowed && lib.choice('notifyAsked', '').isEmpty) { lib.choose('notifyAsked', 'yes'); unawaited(Notices.one.allow()); }
    } catch (e) { _say(e is NoHome && e.code == 'refused' ? 'This question is over' : _why(e)); }
    return true;
  }

  VoidCallback? _shut;

  /// This device answers, so that its own answer does not close the card twice.
  bool _mine = false;

  /// The card, for who asked for it: a row of Your devices, or a phone's camera. [sure] as above.
  Future<void> _ask(GuestOut g, {bool sure = false}) async {
    final c = _pages?.context;
    if (c == null || asks.isNotEmpty) return;
    asks = g.ask; _mine = false;
    if (mounted) _guests(); // the banner makes way
    final ok = await _card<bool>(c, (c) {
      _shut = () { if (c.mounted && (ModalRoute.of(c)?.isCurrent ?? false)) Navigator.of(c).pop(); };
      void say(bool ok) { _mine = true; Navigator.of(c).pop(ok); }
      return _sheet(deviceIcon(g.kind), 'Let ${g.name} in?', 'The same number is on ${deviceWhere(g.kind)}', number: g.digits, buttons: [primary('Let it in', () => say(true)), _second('No', () => say(false))]);
    });
    _shut = null;
    put.add(g.ask);
    if (ok != null && mounted) await _answer(g, ok, sure: sure);
    asks = '';
    if (mounted) _guests();
  }

  void _say(String words) {
    // The first one inside the overlay of the pages: the note lies over all of them.
    BuildContext? inside;
    void look(Element e) { if (inside == null) Overlay.maybeOf(e) == null ? e.visitChildElements(look) : inside = e; }
    _pages?.overlay?.context.visitChildElements(look);
    if (inside case final c?) say(c, words);
  }

  /// The admin, or somebody with their PIN. The pages are not there yet when a link started the app.
  Future<bool> _allowed() async {
    if (_pages == null) await WidgetsBinding.instance.endOfFrame;
    BuildContext? inside;
    void look(Element e) { if (inside == null) Overlay.maybeOf(e) == null ? e.visitChildElements(look) : inside = e; }
    final all = _pages?.overlay?.context;
    if (all != null && all.mounted) all.visitChildElements(look);
    final at = inside;
    return at != null && at.mounted && await askAdmin(at);
  }

  Future<void> _link(Uri u) async {
    final h = home!, at = u.queryParameters['at'] ?? '', key = u.queryParameters['key'] ?? '', ask = u.queryParameters['ask'] ?? '';
    // Anybody can make such a link: it may only lead to a computer that is near.
    if (!nearAddress(at: at)) return _say('This code does not lead to a computer at home');
    if (u.host == 'allow' && RegExp(r'^[0-9a-f]{16}$').hasMatch(ask)) {
      if (!h.joined) return _say('Join on this device first: Settings, Your devices');
      if (!await _allowed()) return;
      if (asks == ask) return;
      try { final g = await h.guest(ask); await _ask(g, sure: true); } catch (e) { _say(e is NoHome && e.code == 'refused' ? 'This code is too old. A new one is on the other device' : _why(e)); }
      return;
    }
    if (u.host != 'join' || !RegExp(r'^[0-9a-f]{32}$').hasMatch(key)) return;
    final host = at.split(':').first, c = _pages?.context;
    if (c == null || !c.mounted) return;
    if (h.joined && h.address.split(':').first == host) return _say('This device has already joined');
    if (h.joined || lib.services.isNotEmpty) {
      if (!await _allowed() || !c.mounted) return;
      final ok = await _card<bool>(c, (c) => _sheet('server', h.joined ? 'Join another home?' : 'Join this home?', h.joined ? 'This device leaves ${h.name} and joins the one at $host. What it has goes there.' : 'Its TV services, lists and progress go to the computer at $host, and come together with what is there.', buttons: [
        primary('Join', () => Navigator.of(c).pop(true)), _second('No', () => Navigator.of(c).pop(false))]));
      if (ok != true) return;
    }
    try {
      final f = await h.at(at), pages = _pages;
      if (f.new_ && h.account == null) { await pages?.push(MaterialPageRoute<void>(builder: (_) => LoginPage(found: [f]))); return; }
      await h.join(at, key: f.new_ ? '' : key);
    } catch (e) { return _say(e is NoHome && e.code == 'code' ? 'This code is too old. A new one is on the other device' : _why(e)); }
    final now = _pages?.context;
    if (now == null || !now.mounted) return;
    await _card<void>(now, (c) => _sheet('check', 'You’re in', 'Your people, lists and progress are here', buttons: [primary('Start watching', () => Navigator.of(c).pop())]));
  }

  @override
  Widget build(BuildContext context) => Material(type: MaterialType.transparency, child: JoinNote(
    asks: came.isEmpty ? now : null, came: came.firstOrNull,
    onAnswer: (ok) { if (now case final g?) unawaited(_answer(g, ok)); },
    onAway: () { if (came.isNotEmpty) { _next?.cancel(); _then(); } else if (now case final g?) { _away(g.ask); } }));
}
