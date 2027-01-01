import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'care_copies.dart' show Field, primaryBusy;
import 'care_parts.dart';
import 'services.dart';

/// What a plug-in can ask for: an icon, and what it means. The names come from Home.
const _means = {
  'events': ('send', 'What starts and stops, new titles, recordings'),
  'people': ('users', 'Names of people and devices'),
  'rows': ('list', 'Only titles you already have'),
  'about': ('info', 'Descriptions, posters and ratings'),
};

typedef _Rights = List<(String, String)>;

/// Small programs beside Home that help it (docs/plugins.md): each gets only what an admin allowed.
class PluginsPane extends StatelessWidget {
  const PluginsPane({super.key});

  Future<void> _add(BuildContext context, _Rights rights, CareNow now) async {
    final made = await panel<(PluginOf, String)>(context, 'Add a plug-in', (_) => _Add(now.care));
    if (made == null || !context.mounted) return;
    final (p, secret) = made;
    final on = await panel<bool>(context, 'What may “${p.name}” do?', (_) => _Agree(now.care, p, rights));
    await now.again();
    if (on != true || !context.mounted) return;
    await showSecret(context, p, secret);
  }

  static String _how(PluginOf p, _Rights rights) => p.paused ? 'Paused, it failed too often: ${p.words}' : !p.on ? 'Off' : !p.good ? 'The last time it did not work: ${p.words}'
    : p.may.isEmpty ? 'On, but it may do nothing' : [for (final (id, words) in rights) if (p.may.contains(id) && id != 'people') words].join(', ');

  @override
  Widget build(BuildContext context) => CarePane<(List<PluginOf>, _Rights)>(ask: (c) => c.plugins(), build: (context, n, now) => Inside([
    const Words('A plug-in is a small program of your own or from somebody you trust. It runs beside Home, never in it, and gets only what you allow.'),
    const SizedBox(height: 16),
    for (final p in n.$1) Two(const Ic('unplug', color: Hue.soft), p.name, _how(p, n.$2), bad: p.paused || p.on && !p.good,
      end: Dot(p.paused ? Health.wait : !p.on ? Health.unknown : p.good ? Health.good : Health.wait), onTap: () async { await panel<void>(context, p.name, (_) => _One(now.care, p, n.$2)); await now.again(); }),
    On('plus', 'Add a plug-in', () => _add(context, n.$2, now)),
  ]));
}

Future<void> showSecret(BuildContext context, PluginOf p, String secret) => panel<void>(context, 'The secret for “${p.name}”', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
  const Words('Home signs each question with it, so that the plug-in knows who asks. Give it to the plug-in now. It is not shown again.'), const SizedBox(height: 16), ToCopy(secret, what: 'Copy the secret'), const SizedBox(height: 22), primary('Done', () => Navigator.pop(c), icon: null)]));

/// One right with its switch.
class _May extends StatelessWidget {
  const _May(this.id, this.name, this.on, this.onTap);
  final String id, name;
  final bool on;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final (icon, words) = _means[id] ?? ('info', '');
    return Semantics(toggled: on, child: Two(Ic(icon, color: Hue.soft), name, words, end: Toggle(on), onTap: onTap));
  }
}

class _Add extends StatefulWidget {
  const _Add(this.care);
  final Care care;
  @override
  State<_Add> createState() => _AddState();
}

class _AddState extends State<_Add> {
  String url = '';
  String? wrong;
  bool busy = false;

  Future<void> _go() async {
    setState(() { busy = true; wrong = null; });
    try {
      final made = await widget.care.addPlugin(url.trim());
      if (mounted) Navigator.pop(context, made);
    } catch (e) { if (mounted) setState(() { busy = false; wrong = careWhy(e); }); }
  }

  @override
  Widget build(BuildContext context) => Padding(padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    const Words('Home asks it what it is and what it wants. It can do nothing until you agree.'), const SizedBox(height: 16),
    Field('Its address', '', (v) => url = v, keyboard: TextInputType.url, error: wrong), const SizedBox(height: 18), primaryBusy('Ask it', busy, _go, icon: null),
  ]));
}

/// What a new one wants. Names are never given by themselves.
class _Agree extends StatefulWidget {
  const _Agree(this.care, this.p, this.rights);
  final Care care;
  final PluginOf p;
  final _Rights rights;
  @override
  State<_Agree> createState() => _AgreeState();
}

class _AgreeState extends State<_Agree> {
  late final may = {...widget.p.can}..remove('people');
  bool busy = false;
  String wrong = '';

  Future<void> _go() async {
    setState(() { busy = true; wrong = ''; });
    try {
      await widget.care.changePlugin(widget.p, {'may': [...may], 'on': true});
      if (mounted) Navigator.pop(context, true);
    } catch (e) { if (mounted) setState(() { busy = false; wrong = careWhy(e); }); }
  }

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    if (widget.p.about.isNotEmpty) ...[Words(widget.p.about), const SizedBox(height: 8)],
    for (final (id, name) in widget.rights) if (widget.p.can.contains(id)) _May(id, name, may.contains(id), () => setState(() => may.contains(id) ? may.remove(id) : may.add(id))),
    if (wrong.isNotEmpty) Semantics(liveRegion: true, child: Text(wrong, style: type(15, 600, Hue.wait, 21))),
    const SizedBox(height: 18),
    Wrap(spacing: 12, runSpacing: 12, crossAxisAlignment: WrapCrossAlignment.center, children: [primaryBusy('Switch it on', busy, _go, icon: null), Pill('Not now', () => Navigator.pop(context, false))]),
  ]);
}

class _One extends StatefulWidget {
  const _One(this.care, this.p, this.rights);
  final Care care;
  final PluginOf p;
  final _Rights rights;
  @override
  State<_One> createState() => _OneState();
}

class _OneState extends State<_One> {
  late PluginOf p = widget.p;
  bool busy = false, good = true;
  String said = '';

  Future<bool> _do(Future<void> Function() f) async {
    if (busy) return false;
    setState(() { busy = true; said = ''; });
    var ok = true;
    try { await f(); } catch (e) { said = careWhy(e); ok = good = false; }
    if (mounted) setState(() => busy = false);
    return ok;
  }

  void _set(Map<String, Object> to) => _do(() async => p = await widget.care.changePlugin(p, to));
  void _may(String id) => _set({'may': [for (final c in p.can) if (p.may.contains(c) != (c == id)) c]});

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Words('${p.to}${p.version.isEmpty ? '' : ', version ${p.version}'}'), const SizedBox(height: 6),
    Line('unplug', 'Use it', said: 'Use it, ${p.on && !p.paused ? 'on' : 'off'}', end: Toggle(p.on && !p.paused), onTap: () => _set({'on': !p.on || p.paused})),
    if (p.paused) Padding(padding: const EdgeInsets.only(bottom: 8), child: Text('It failed 10 times one after the other, so Home stopped asking it. ${p.words}', style: type(15, 600, Hue.wait, 21))),
    for (final (id, name) in widget.rights) if (p.can.contains(id)) _May(id, name, p.may.contains(id), () => _may(id)),
    const Rule(8, 8),
    Line('reload', 'Ask it again', value: busy ? 'One moment' : '', onTap: () => _do(() async { p = await widget.care.againPlugin(p); good = p.good; said = good ? 'It answers.' : p.words; })),
    if (said.isNotEmpty) Semantics(liveRegion: true, child: Text(said, style: type(15, 600, good ? Hue.good : Hue.wait, 21))),
    Line('key', 'New secret', onTap: () async {
      if (!await askFirst(context, 'A new secret for ${p.name}?', 'The old one stops at once. The plug-in needs the new one.', 'Make it')) return;
      var secret = '';
      if (await _do(() async => secret = await widget.care.newPluginSecret(p)) && context.mounted) await showSecret(context, p, secret);
    }),
    Line('trash', 'Remove', onTap: () async {
      if (!await askFirst(context, 'Remove ${p.name}?', 'Home asks it nothing any more. Its rows go, and what it said about your titles, too.', 'Remove')) return;
      if (await _do(() => widget.care.dropPlugin(p)) && context.mounted) Navigator.pop(context);
    }),
    const SizedBox(height: 14), primary('Done', () => Navigator.pop(context), icon: null),
  ]);
}
