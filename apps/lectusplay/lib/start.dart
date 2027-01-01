import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart' hide Step;

import 'data.dart';
import 'engine.dart';
import 'faces.dart';
import 'go.dart';
import 'intro.dart';
import 'parts.dart';
import 'screens/add.dart' show AddScreen;
import 'screens/devices.dart' show homeOf;
import 'screens/login.dart' show LoginPage;
import 'screens/admin.dart' show PeopleList;
import 'screens/people.dart' show PersonEdit;
import 'limits.dart';
import 'people.dart' show adminElsewhere;
import 'screens/time_up.dart';
import 'screens/services.dart' show Plain;
import 'screens/sign_in.dart' show broken;
import 'screens/welcome.dart';
import 'screens/who.dart';
import 'shell.dart';
import 'screens/no_tv.dart' show hasTv;

/// The first lists on their way. A sign-in page hands them over as soon as the login works, and the page of the first person shows how far they are.
class Arriving extends ChangeNotifier {
  static final one = Arriving();
  StreamSubscription<List<Step>>? _sub;
  Stream<List<Step>> Function()? _again;
  List<Step> steps = const [];

  /// One sentence when it did not work.
  String? why;
  double part = 0;
  int titles = 0;
  bool get busy => _sub != null;

  /// For a sign-in page, with each new list of [steps]: true once the login works and nobody has said who they are. The page then forgets its [sub] without
  /// cancelling it, and does nothing more. [again] begins anew after a break; [login] is kept until the lists are there, to go on after the app was closed.
  static bool take(StreamSubscription<List<Step>> sub, List<Step> steps, {required Stream<List<Step>> Function() again, SignIn? login}) {
    final s = _StartState._here;
    if (s == null || !s._waits || steps.any((s) => s.failed) || !steps.any((s) => s.done || s.note.isNotEmpty)) return false;
    one._follow(sub, steps, again);
    s._signedIn(login);
    return true;
  }

  void _follow(StreamSubscription<List<Step>> sub, List<Step> sofar, Stream<List<Step>> Function() again) {
    _sub = sub; _again = again; why = null; part = 0; titles = 0;
    sub..onData(_show)..onError((Object _) => _end(broken.note))..onDone(_end);
    _show(sofar);
  }

  void again() {
    if (busy || _again == null) return;
    _follow(_again!().listen(null), const [], _again!);
  }

  void _show(List<Step> l) {
    steps = l;
    var done = 0.0, n = 0;
    for (final s in l) {
      final c = const {'Channels', 'Movies', 'Shows'}.contains(s.name) ? int.tryParse(RegExp(r'[\d,]+').firstMatch(s.note)?[0]?.replaceAll(',', '') ?? '') ?? 0 : 0;
      n += c;
      done += s.name == 'Guide' ? 0 : s.done ? 1 : c / (c + 6000); // how many come is not known before they are there
    }
    titles = n;
    final to = done / 4;
    if (to > part) part = to.clamp(0, 1);
    notifyListeners();
  }

  void _end([String? words]) {
    _sub?.cancel();
    _sub = null;
    final bad = steps.where((s) => s.failed).firstOrNull;
    why = words ?? (bad == null ? null : bad.note.isEmpty ? broken.note : bad.note);
    if (why == null) part = 1;
    notifyListeners();
  }

  /// Lets go of them; without [stop] what is still coming, such as the guide, comes all the same.
  void forget({bool stop = false}) { if (stop) { _sub?.cancel(); } else { _sub?..onData(null)..onError((Object _) {})..onDone(null); } _sub = _again = why = null; steps = const []; part = 0; titles = 0; }
}

/// The pages of others that this one leads to.
abstract final class _Ways {
  static void add(BuildContext context) => Go.add(context);
  static Future<void> join(BuildContext context) async =>
    homeOf(LibraryOf.read(context)).joined ? AddScreen.devices(context) : Go.to(context, const LoginPage());
  static void people(BuildContext context) => Go.to(context, Plain('People', children: [Padding(padding: const EdgeInsets.symmetric(horizontal: 4), child: PeopleList(onTap: (id) => Go.to(context, PersonEdit(LibraryOf.read(context).people.firstWhere((p) => p.id == id)))))]));
  static void person(BuildContext context) => Go.to(context, const PersonEdit(null));
}

enum _Page { none, welcome, account, person, who }

/// What stands before Home: the welcome when nothing is set up, "Create your account" and what to add the first time, and "Who's watching?" when several people watch here.
/// Home is made ready behind it, and the picture that was chosen flies to its place there.
class Start extends StatefulWidget {
  const Start({super.key, this.quiet = false, this.again = false});

  /// Begins with Home and asks nothing by itself, for the tests of other pages.
  final bool quiet;

  /// The app was only built anew, in another colour: nobody has to say again who is watching.
  final bool again;

  /// Asks who is watching. [Who] does it; the answer can be put off.
  static void ask() => _StartState._here?._ask(free: true);

  /// Who watches has been chosen, and their PIN was typed when they have one. Until then nobody is the admin.
  static bool get inside => _StartState._here?.entered ?? true;

  /// Nothing goes on by itself while somebody signs in to a home: everything comes from there first.
  static void hold() => _StartState._here?.joining = true;
  static void release() {
    final s = _StartState._here;
    if (s != null) WidgetsBinding.instance.addPostFrameCallback((_) { if (s.mounted) s._joined(); });
  }

  /// Somebody signed in with their own password: the app is open as them, without a PIN.
  static void enter(Library lib, String id) {
    final s = _StartState._here;
    if (s == null) { if (lib.me.id != id && lib.people.any((p) => p.id == id)) lib.become(id); } else { s._enter(id); }
  }

  /// The opening was seen already, in this window of a browser.
  static bool opened = false;

  /// Somebody came in just now.
  static final came = ValueNotifier(0);

  static const away = Duration(minutes: 30), flight = Duration(milliseconds: 340);
  static const ease = Cubic(.22, .8, .24, 1); // the same as Veil.EASE on the TV

  /// What time it is; a test can say otherwise.
  static DateTime Function() clock = DateTime.now;
  @override
  State<Start> createState() => _StartState();
}

class _StartState extends State<Start> with SingleTickerProviderStateMixin {
  static _StartState? _here;
  late final Library lib = LibraryOf.read(context);
  late final AppLifecycleListener life;
  late final gone = AnimationController(vsync: this, duration: Start.flight);
  final arriving = Arriving.one, picture = GlobalKey();
  var page = _Page.none;

  /// The opening is on the screen (pages).
  late bool intro = !widget.quiet && !widget.again && !Start.opened && lib.choice('intro', 'on') != 'off' && !WidgetsBinding.instance.platformDispatcher.accessibilityFeatures.disableAnimations;

  /// The page to add something comes after the opening: under another page that would stand still, and it takes every key.
  bool _next = false;

  /// [free]: it can be closed. [pressed]: goes on by itself as soon as there is something to watch.
  bool free = false, leaving = false, pressed = false, knew = false, joining = false, _signed = false, _mine = false, entered = true;
  late String who = lib.me.id;
  Rect? from, to;
  Person? flier;
  String flying = '';
  DateTime? left;

  @override
  void initState() {
    super.initState();
    _here = this;
    knew = _known;
    life = AppLifecycleListener(onInactive: _left, onHide: _left, onResume: _back);
    if (!widget.quiet && !(widget.again && lib.services.isNotEmpty)) _begin();
    lib.addListener(_changed);
    arriving.addListener(_go);
  }

  @override
  void dispose() {
    if (identical(_here, this)) _here = null;
    lib.removeListener(_changed);
    arriving.removeListener(_go);
    life.dispose();
    gone.dispose();
    super.dispose();
  }

  // ---- where to begin, and what comes next

  /// Somebody here has said a name.
  bool get _known => lib.people.length > 1 || lib.people.any((p) => p.name != 'Me');
  bool get _waits => page == _Page.welcome && !knew;
  bool get _ready => lib.services.any((s) => s.channels + s.movies + s.shows > 0) || lib.services.isNotEmpty && !arriving.busy;

  void _begin() {
    final step = lib.choice('start', '');
    if (lib.services.isNotEmpty) {
      WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _login(null); });
      page = step == 'person' ? _Page.person : lib.pinOf(lib.me.id) || lib.people.length > 1 && lib.choice('askwho', 'true') == 'true' ? _Page.who : _Page.none;
      entered = page != _Page.who;
      return;
    }
    final login = _kept;
    if (step == 'person' && login != null) {
      page = _Page.person;
      Stream<List<Step>> again() => lib.signIn(login);
      arriving._follow(again().listen(null), const [], again);
      return;
    }
    page = step == 'account' ? _Page.account : _Page.welcome;
    if (step.isNotEmpty && page == _Page.welcome && _waitsFor == null) { if (intro) { _next = true; } else { WidgetsBinding.instance.addPostFrameCallback((_) { if (mounted) _add(); }); } }
  }

  /// The login whose lists are not there yet, so that nobody types it twice.
  void _login(SignIn? l) {
    if (l == null && lib.choice('startLogin', '').isEmpty) return;
    lib.choose('startLogin', l == null ? '' : jsonEncode({'addresses': l.addresses, 'user': l.user, 'password': l.password, 'playlist': l.playlist}));
  }

  SignIn? get _kept {
    try {
      final m = jsonDecode(lib.choice('startLogin', '')) as Map, list = m['playlist'] as String;
      return list.isNotEmpty ? SignIn.playlist(list) : SignIn.xtream((m['addresses'] as List).cast(), m['user'] as String, m['password'] as String);
    } catch (_) { return null; }
  }

  void _signedIn(SignIn? login) {
    lib.choose('start', 'person');
    _login(login);
    _home();
    setState(() => page = _Page.person);
  }

  void _home() => Navigator.of(context).popUntil((r) => r.isFirst);

  /// Lists or people came, also from another device: the people first, then the services.
  void _changed() {
    if (widget.quiet || !mounted || leaving || joining) return;
    final has = lib.services.isNotEmpty;
    if (has && !arriving.busy) _login(null);
    if ((page == _Page.welcome || page == _Page.account) && has) {
      _home();
      if (knew && (_signed && entered || !lib.pinOf(lib.me.id))) { _leave(); lib.choose('start', ''); return; } // its own state first: a choice calls this again
      knew = _known;
      setState(() { page = knew || lib.pinOf(lib.me.id) ? _Page.who : _Page.person; entered = page != _Page.who; });
      lib.choose('start', knew ? '' : 'person');
    } else if (page == _Page.person && !_mine && !knew && _known) { // the people came after all
      knew = true;
      setState(() { page = _Page.who; entered = false; });
      lib.choose('start', '');
    } else if (page == _Page.none && !has) { // the last service was removed
      setState(() { knew = _known; page = _Page.welcome; });
    } else if (page == _Page.none && lib.me.id != who && !_looks) { // who watched here was removed on another device
      who = lib.me.id;
      if (lib.pinOf(who)) _ask(free: false);
    }
    _go();
  }

  bool get _looks => switch (lib) { final Limits l => l.looking, _ => false };

  /// The admin, when only they can add something to a home without services.
  String? get _waitsFor => page == _Page.welcome && !lib.me.admin && lib.services.isEmpty && homeOf(lib).joined ? lib.people.where((p) => p.admin).firstOrNull?.name ?? 'The admin' : null;

  void _add() { lib.choose('start', 'add'); _Ways.add(context); }

  /// Who has an account, or a name from before, only needs something to watch.
  void _started() { if (knew) { _add(); } else { setState(() => page = _Page.account); } }

  /// The account stays on this device until there is a home (lib/home_sync.dart).
  Future<void> _made(Person p, String password) async {
    final home = homeOf(lib), fresh = home.fresh;
    // A new home takes the picture and the colour from who is here.
    if (fresh != null) { lib.savePerson(p); await home.setUp(fresh, p.name, password); } else if (password.isNotEmpty) { await home.setLogin(lib.me.id, p.name, password); }
    if (!mounted) return;
    _keep(p);
    setState(() => page = _Page.welcome);
    _add();
  }

  void _joined() {
    joining = false;
    _changed();
    // A home that is still empty: what to watch comes next.
    if (page == _Page.welcome && lib.services.isEmpty && homeOf(lib).joined) {
      _home();
      if (_waitsFor == null) { _add(); } else { setState(() {}); }
    }
  }

  void _enter(String id) {
    joining = knew = entered = _signed = true;
    who = id;
    if (lib.me.id != id && lib.people.any((p) => p.id == id)) lib.become(id); // otherwise as soon as the home sends them
    if (page == _Page.none || lib.services.isEmpty) return;
    _leave();
    lib.choose('start', '');
  }

  void _keep(Person p) {
    _mine = true;
    lib.savePerson(p);
    knew = true;
    _mine = false;
  }

  void _go() {
    if (!mounted || page != _Page.person || leaving) return;
    if (!pressed || !_ready) { setState(() {}); return; }
    final b = picture.currentContext?.findRenderObject() as RenderBox?;
    _leave(b == null ? null : b.localToGlobal(Offset.zero) & b.size, lib.me);
    _login(null);
    lib.choose('start', '');
  }

  // ---- who is watching

  void _left() => left ??= Start.clock();
  void _back() {
    final l = left;
    left = null;
    if (l == null || widget.quiet || page != _Page.none || !lib.pinOf(lib.me.id) && (lib.people.length < 2 || lib.choice('askwho', 'true') != 'true') || deck.engine != null || Start.clock().difference(l) < Start.away) return;
    _ask(free: false);
  }

  void _ask({required bool free}) {
    if (page != _Page.none || leaving) return;
    _home();
    setState(() { page = _Page.who; this.free = free; if (!free) entered = false; });
    if (free && !MediaQuery.disableAnimationsOf(context)) gone..duration = const Duration(milliseconds: 200)..reverse(from: 1);
  }

  /// Their own PIN; a child needs the admin's to become somebody without one.
  bool _locked(Person p) => !(entered && p.id == lib.me.id) && (lib.pinOf(p.id) || lib.me.kids && !p.kids && lib.hasPin);

  /// Only the admin changes the people.
  Future<void> _change(void Function(BuildContext) go) async {
    if (leaving || !await askAdmin(context) || !mounted || leaving) return;
    go(context);
  }

  Future<void> _pick(Person p, Rect at) async {
    if (leaving || _locked(p) && !await (lib.pinOf(p.id) ? comeIn(context, p) : askAdmin(context)) || !mounted || leaving) return;
    who = p.id;
    if (p.id != lib.me.id) lib.become(p.id);
    await _leave(at, p);
  }

  /// Home is made for this person first; then it comes in while the picture flies to its place.
  Future<void> _leave([Rect? at, Person? p]) async {
    setState(() { leaving = entered = true; who = lib.me.id; from = at; flier = p; });
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted) return;
    Start.came.value++;
    final calm = MediaQuery.disableAnimationsOf(context);
    setState(() { to = calm || at == null ? null : _WhoState._place(MediaQuery.sizeOf(context)); flying = to == null ? '' : lib.me.id; });
    gone.duration = calm ? const Duration(milliseconds: 120) : Start.flight;
    await gone.forward(from: 0).orCancel.catchError((_) {});
    if (!mounted) return;
    arriving.forget();
    setState(() { page = _Page.none; leaving = pressed = false; to = null; flying = ''; });
    gone.value = 0;
  }

  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), covered = page != _Page.none, home = widget.quiet || lib.services.isNotEmpty;
    final first = switch (page) {
      _Page.none => null,
      _Page.welcome => WelcomePage(onBegin: _started, onJoin: () => _Ways.join(context), waits: _waitsFor),
      _Page.account => PersonPage(me: lib.me, must: homeOf(lib).fresh != null, onDone: _made, onBack: kIsWeb ? null : () { lib.choose('start', ''); setState(() => page = _Page.welcome); }, // there is nothing before it at a Home
        onKeep: (p) { lib.choose('start', 'account'); lib.savePerson(p); }),
      _Page.person => PersonPage(me: lib.me, arriving: arriving, ready: _ready, picture: picture, gone: to != null, onKeep: _keep, onDone: (p, password) async {
          if (password.isNotEmpty) await homeOf(lib).setLogin(lib.me.id, p.name, password);
          if (mounted) { _keep(p); pressed = true; _go(); }
        },
        onLogin: () { arriving.forget(stop: true); _login(null); setState(() { page = _Page.welcome; pressed = false; knew = false; }); _add(); }),
      _Page.who => WhoPage(people: lib.people, me: lib.me, locked: _locked, gone: flying, onPick: _pick, onAdd: adminElsewhere ? null : () => _change(_Ways.person), onEdit: adminElsewhere ? null : () => _change(_Ways.people), onClose: free ? _leave : null),
    };
    return PopScope(
      canPop: !(page == _Page.who && free) && page != _Page.account,
      onPopInvokedWithResult: (did, _) { if (did || leaving) return; if (page == _Page.account) { if (!kIsWeb) setState(() => page = _Page.welcome); } else { _leave(); } },
      child: Stack(fit: StackFit.expand, children: [
        if (home) TickerMode(key: const ValueKey('home'), enabled: !covered || leaving, child: ExcludeSemantics(excluding: covered, child: ExcludeFocus(excluding: covered, child: Shell(key: ValueKey('home ${lib.me.id}'), start: hasTv(lib) && lib.choice('startwith', 'home') != 'home' ? 1 : 0)))),
        if (first != null) FocusScope(key: const ValueKey('page'), child: IgnorePointer(ignoring: leaving, child: FadeTransition(opacity: ReverseAnimation(CurvedAnimation(parent: gone, curve: Curves.easeOut)), child: AnimatedSwitcher(
          duration: const Duration(milliseconds: 240), layoutBuilder: (now, before) => Stack(fit: StackFit.expand, children: [...before, ?now]), child: KeyedSubtree(key: ValueKey(page), child: first))))),
        if ((to, flier) case (final to?, final p?) when from != null) AnimatedBuilder(key: const ValueKey('flight'), animation: gone, builder: (_, _) {
          final r = Rect.lerp(from, to, Start.ease.transform(gone.value))!;
          return Positioned.fromRect(rect: r, child: IgnorePointer(child: Face.of(p, size: r.width)));
        }),
        if (intro) Positioned.fill(key: const ValueKey('intro'), child: Intro(flies: !covered, done: () { setState(() => intro = false); if (_next) { _next = false; _add(); } })),
      ]));
  }
}

/// The small picture of who is watching. It opens "Who's watching?".
class Who extends StatefulWidget {
  const Who({super.key, this.size = 32, this.beside = false, this.node});
  final double size;

  final FocusNode? node;

  /// The name appears at its right side.
  final bool beside;
  @override
  State<Who> createState() => _WhoState();
}

class _WhoState extends State<Who> {
  static final _all = <_WhoState>[];
  final face = GlobalKey();

  /// Where the picture is on the screen, for the one that flies there.
  static Rect? _place(Size screen) {
    for (final w in _all.reversed) {
      final b = w.face.currentContext?.findRenderObject() as RenderBox?;
      if (b == null || !b.attached || !b.hasSize || b.size.isEmpty) continue;
      final r = b.localToGlobal(Offset.zero) & b.size;
      if ((Offset.zero & screen).overlaps(r)) return r;
    }
    return null;
  }

  @override
  void initState() { super.initState(); _all.add(this); }
  @override
  void dispose() { _all.remove(this); super.dispose(); }
  @override
  Widget build(BuildContext context) {
    final me = LibraryOf.of(context).me;
    return Named(me.name, beside: widget.beside, child: RoundChoice(label: 'Who’s watching, ${me.name}', node: widget.node, size: widget.size, onTap: Start.ask, child: (on) => Face.of(me, key: face, size: widget.size, on: on)));
  }
}
