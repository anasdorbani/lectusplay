import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../home_sync.dart';
import '../look.dart';
import '../outside.dart';
import '../parts.dart';
import 'care_copies.dart' show Field, primaryBusy;
import 'care_parts.dart';
import 'devices.dart' show homeOf;
import 'join_note.dart' show deviceIcon;
import 'services.dart';

/// "this phone", "this computer".
String get _here => switch (HomeSync.deviceKind) { 'phone' => 'phone', 'tablet' => 'tablet', 'browser' => 'browser', _ => 'computer' };

/// Why Home sent a proxy away, in one sentence.
String whyRefused(Away a) => switch (a.why) {
  'proxy' => 'A call came through ${a.refused}, which is not allowed yet.', 'https' => 'A call came through ${a.refused} without a lock (https).', _ => 'A call came through ${a.refused} for another address.' };

/// Where using LectusPlay away from home stands, in one sentence, and only the next step.
class AwayPane extends StatelessWidget {
  const AwayPane({super.key});

  static (String, String) _says(Away a) => switch (a.state) {
    'own' => ('Ready. Everybody finds Home at your own address.', a.own),
    'ready' => ('Ready. This $_here finds Home everywhere.', 'Tailscale is the private way between your devices. Nobody else can use it.'),
    'home' when kIsWeb => ('Home is ready.', 'A device needs Tailscale, too, to find it away from home.'),
    'home' || 'here' => ('One thing is missing.', a.state == 'home' ? 'Home is ready, this $_here is not yet.' : 'This $_here is ready, Home is not yet.'),
    _ => ('At home everything works.', 'To watch elsewhere, too, your devices need a private way to Home. Tailscale makes one, and is free for a household.'),
  };

  @override
  Widget build(BuildContext context) => CarePane<Away>(ask: (c) => c.away(), every: const Duration(seconds: 15), build: (context, a, now) {
    final (big, small) = _says(a);
    final lib = LibraryOf.of(context), home = a.stands == 'on', here = a.state == 'ready' || a.state == 'here', own = a.state == 'own';
    void get() async { if (!await Outside.open('https://tailscale.com/download') && context.mounted) say(context, 'No browser could be opened.'); }
    return Inside([
      Words(big, big: true), const SizedBox(height: 8), Words(small),
      const SizedBox(height: 30),
      _Way(home: home || own, way: a.state == 'ready' || own, here: here || own),
      const SizedBox(height: 22),
      if (!own) ...[
        _Step(1, 'Tailscale on the computer of Home', done: home, now: const {'get', 'sign_in', 'switch_on'}.contains(a.next), words: switch (a.next) {
          'get' => 'Install it there and sign in. An account with Google, Apple or Microsoft is enough.', 'sign_in' => 'It is there. Open it and sign in.', 'switch_on' => 'It is there, but switched off.', _ => '' }, button: a.next == 'get' ? Pill('Get it', get) : null),
        if (!kIsWeb) _Step(2, 'Tailscale on this $_here', done: here, now: const {'get_here', 'switch_on_here'}.contains(a.next), words: here ? '' : 'Install it, sign in with the same account and switch it on.', button: a.next == 'get_here' ? Pill('Get it', get) : null),
        if (!kIsWeb) _Step(3, 'Try it once', done: a.state == 'ready' && a.devices.any((d) => d.way == 'used'), now: a.state == 'ready' && !a.devices.any((d) => d.way == 'used'), words: a.state == 'ready' ? 'Switch Wi-Fi off and play something.' : ''),
      ],
      if (a.devices.isNotEmpty) const Over('Your devices'),
      for (final d in a.devices) Two(Ic(deviceIcon(d.kind), color: Hue.soft), d.name, switch (d.way) { 'used' => d.used == null ? 'Used away from home' : 'Used away ${onDay(dayWords(d.used!, lib.now))}', 'ready' => 'Ready', _ => d.kind == 'tv' ? 'Stays at home' : 'Only at home' },
        end: Dot(d.way == 'home' ? Health.unknown : Health.good)),
      const Rule(24, 8),
      On('globe', 'An address of your own', () => Further.to(context, 'An address of your own', const OwnPane()), value: a.own.isEmpty ? '' : a.on ? 'On' : 'Off', health: a.own.isEmpty || !a.on ? null : a.refused.isEmpty ? Health.good : Health.wait),
      if (a.addresses.isNotEmpty) Press(label: 'Where devices look for Home', onTap: () => Further.to(context, 'Where devices look for Home', const _Addresses()), radius: 10, child: SizedBox(height: 56, child: Row(children: [
        const Ic('server', color: Hue.soft), const SizedBox(width: 16), Expanded(child: Text('Where devices look for Home', style: type(17, 600, careWhite, 22))), const Ic('right', size: 20, color: Hue.dim)]))),
    ]);
  });
}

/// Home, the private way, this device; what is ready is purple, and so are the lines between.
class _Way extends StatelessWidget {
  const _Way({required this.home, required this.way, required this.here});
  final bool home, way, here;
  @override
  Widget build(BuildContext context) {
    Widget one(String icon, String name, bool on) => SizedBox(width: MediaQuery.sizeOf(context).width < 390 ? 88 : MediaQuery.sizeOf(context).width < 700 ? 92 : 108, child: Column(children: [
      AnimatedContainer(duration: const Duration(milliseconds: 240), width: 60, height: 60, alignment: Alignment.center, decoration: BoxDecoration(shape: BoxShape.circle, color: on ? Hue.purple : const Color(0xFF1C1C1C)), child: Ic(icon, size: 24, color: on ? Hue.on : Hue.soft)),
      const SizedBox(height: 10), Text(name, textAlign: TextAlign.center, maxLines: 2, style: type(14, 600, on ? careWhite : Hue.soft, 19))]));
    Widget line(bool on) => Expanded(child: Padding(padding: const EdgeInsets.only(top: 29), child: CustomPaint(size: const Size(double.infinity, 2), painter: _Line(on))));
    return Semantics(label: way ? 'The way to Home is open' : 'The way to Home is not open yet', excludeSemantics: true, child: Center(child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 460), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      one('server', 'Home', home), line(home && way), one('padlock', 'Private way', way), line(here && way), one(deviceIcon(HomeSync.deviceKind), 'This $_here', here)]))));
  }
}

class _Line extends CustomPainter {
  const _Line(this.on);
  final bool on;
  @override
  void paint(Canvas canvas, Size size) {
    final p = Paint()..color = on ? Hue.lilac : const Color(0xFF4A4358)..strokeWidth = 2.5..strokeCap = StrokeCap.round;
    if (on) { canvas.drawLine(Offset.zero, Offset(size.width, 0), p); return; }
    for (var x = 0.0; x < size.width; x += 12) { canvas.drawLine(Offset(x, 0), Offset((x + 5).clamp(0, size.width), 0), p); }
  }
  @override
  bool shouldRepaint(_Line old) => old.on != on;
}

class _Step extends StatelessWidget {
  const _Step(this.n, this.name, {required this.done, required this.now, this.words = '', this.button});
  final int n;
  final String name, words;
  final bool done, now;
  final Widget? button;
  @override
  Widget build(BuildContext context) => Two(SizedBox(width: 24, child: Center(child: done ? const Ic('check', size: 22, color: Hue.good) : Text('$n', style: type(17, 700, now ? careWhite : Hue.dim)))), name, done ? n == 3 ? 'Done' : 'Ready' : now ? words : '', button: now ? button : null);
}

class _Addresses extends StatelessWidget {
  const _Addresses();
  @override
  Widget build(BuildContext context) => CarePane<Away>(ask: (c) => c.away(), build: (context, a, _) {
    final at = homeOf(LibraryOf.of(context)).address;
    return Inside([
      const Words('Each device knows all of them and takes the first that answers and proves to be your Home.'), const SizedBox(height: 12),
      for (final (where, kind) in a.addresses) Two(Ic(switch (kind) { 'home' => 'home', 'tailscale' => 'padlock', _ => 'globe' }, color: Hue.soft), where, '${switch (kind) { 'home' => 'At home', 'tailscale' => 'Private way', 'own' => 'Your own', _ => 'Another one' }}${where == at || where == '$at:${Homes.usualPort}' ? ', used now' : ''}'),
    ]);
  });
}

/// An address of one's own, for a home that has a domain and a reverse proxy.
class OwnPane extends StatelessWidget {
  const OwnPane({super.key});

  /// Who of the people here has no password: they cannot sign in from outside.
  static Future<List<String>> _without(Library lib, Homes home) async { try { final has = {for (final l in await home.logins()) l.who}; return [for (final p in lib.people) if (!has.contains(p.id)) p.name]; } catch (_) { return const []; } }

  @override
  Widget build(BuildContext context) => CarePane<(Away, List<String>)>(ask: (c) async { final lib = LibraryOf.read(context); return (await c.away(), await _without(lib, c.home)); }, build: (context, x, now) => _Own(x.$1, x.$2, now, key: ValueKey('${x.$1.own} ${x.$1.on} ${x.$1.proxies.join()}')));
}

class _Own extends StatefulWidget {
  const _Own(this.a, this.without, this.now, {super.key});
  final Away a;
  final List<String> without;
  final CareNow now;
  @override
  State<_Own> createState() => _OwnState();
}

class _OwnState extends State<_Own> {
  Away get a => widget.a;
  late String address = a.own, proxies = a.proxies.join(', ');
  bool trying = false;

  /// What the last try said: null for not tried.
  (bool, String)? tried;

  List<String> get _list => [for (final p in proxies.split(RegExp(r'[,;\s]+'))) if (p.isNotEmpty) p];
  Future<void> _set(bool on, {List<String>? allow}) => widget.now.does((c) async { await c.setOwn(address: address.trim(), on: on, proxies: allow ?? _list); });

  Future<void> _try() async {
    setState(() { trying = true; tried = null; });
    (bool, String) said;
    try { await widget.now.care.home.prove(a.own); said = (true, 'Home answers there and has proven that it is yours.'); }
    catch (e) { said = (false, e is NoHome && e.code == 'other' ? 'Something else answers there.' : 'Nobody answers there from this device. Look at the reverse proxy and at the name.'); }
    if (mounted) setState(() { trying = false; tried = said; });
    await widget.now.again();
  }

  @override
  Widget build(BuildContext context) {
    final busy = widget.now.busy, changed = address.trim() != a.own || _list.join(',') != a.proxies.join(',');
    Widget check(Health h, String words) => Padding(padding: const EdgeInsets.symmetric(vertical: 8), child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [Padding(padding: const EdgeInsets.only(top: 6), child: Dot(h)), const SizedBox(width: 14), Expanded(child: Words(words))]));
    return Inside([
      const Words('For whoever has a domain and a reverse proxy, such as Caddy, nginx or Traefik. Everybody can then sign in there with their name and password, also in a browser.'),
      const SizedBox(height: 14),
      Line('globe', 'Answer at this address', said: 'Answer at this address, ${a.on ? 'on' : 'off'}', end: Toggle(a.on), onTap: busy ? null : () async {
        if (address.trim().isEmpty) return say(context, 'Type the address first.');
        await _set(!a.on);
      }),
      const SizedBox(height: 10),
      Field('Address, such as https://films.example.org', a.own, (v) => setState(() => address = v), keyboard: TextInputType.url),
      const SizedBox(height: 16),
      Field('Where the proxy is, when not on the computer of Home', a.proxies.join(', '), (v) => setState(() => proxies = v)),
      if (changed) Padding(padding: const EdgeInsets.only(top: 18), child: Align(alignment: Alignment.centerLeft, child: primaryBusy('Save', busy, () => _set(a.on), icon: null))),
      if (a.refused.isNotEmpty) ...[
        const Over('Sent away'), Words(whyRefused(a)),
        if (a.why == 'proxy') Padding(padding: const EdgeInsets.only(top: 12), child: Align(alignment: Alignment.centerLeft, child: Pill('Allow ${a.refused}', busy ? null : () => _set(a.on, allow: {..._list, a.refused}.toList())))),
      ],
      if (a.on && a.own.isNotEmpty) ...[
        const Over('How it stands'),
        if (!kIsWeb) check(trying ? Health.wait : tried == null ? Health.unknown : tried!.$1 ? Health.good : Health.bad, trying ? 'One moment' : tried?.$2 ?? 'Not tried from this device yet.'),
        check(Health.good, 'The connection is locked (https).'),
        if (widget.without.isNotEmpty) check(Health.wait, '${widget.without.length == 1 ? '${widget.without.first} has' : '${widget.without.take(3).join(', ')}${widget.without.length > 3 ? ' and ${widget.without.length - 3} more' : ''} have'} no password yet, and can only watch there on a device that has joined at home.'),
        if (!kIsWeb) Padding(padding: const EdgeInsets.only(top: 12), child: Align(alignment: Alignment.centerLeft, child: Pill('Try it now', trying ? null : _try))),
      ],
    ]);
  }
}
