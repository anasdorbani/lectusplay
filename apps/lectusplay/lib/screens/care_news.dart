import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'care_copies.dart' show Field, primaryBusy;
import 'care_parts.dart';
import 'services.dart';

typedef _News = ({List<Hook> all, List<(String, String)> events});

/// What Home knows to talk to: how each is called, and what stands over its address and its key.
const _forms = [('ntfy', 'ntfy', 'Address with the topic', 'Token, if it needs one'), ('gotify', 'Gotify', 'Address of the server', 'Token of the app'), ('discord', 'Discord', 'Address of the webhook', ''), ('plain', 'Another program', 'Address', '')];

/// Programs that hear when something happens.
class NewsPane extends StatelessWidget {
  const NewsPane({super.key});

  Future<void> _add(BuildContext context, _News n, CareNow now) async {
    final made = await panel<(String, String)>(context, 'Send news to', (_) => _Add(now.care, n.events));
    if (made == null || !context.mounted) return;
    await now.again();
    if (!context.mounted || made.$2.isEmpty) return;
    await panel<void>(context, 'The secret for “${made.$1}”', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const Words('Each message is signed with it, so that the program knows it is from your home. Copy it now. It is not shown again.'), const SizedBox(height: 16), ToCopy(made.$2, what: 'Copy the secret'), const SizedBox(height: 22), primary('Done', () => Navigator.pop(c), icon: null)]));
  }

  @override
  Widget build(BuildContext context) => CarePane<_News>(ask: (c) async { final (all, events) = await c.hooks(); return (all: all, events: events); }, build: (context, n, now) {
    final lib = LibraryOf.of(context);
    return Inside([
      const Words('Home can tell a program when somebody starts a movie, when something is new, or when it has a problem.'),
      const SizedBox(height: 16),
      for (final h in n.all) Two(const Ic('send', color: Hue.soft), h.name, !h.on ? 'Off' : h.last == null ? 'To ${h.to}. Nothing was sent yet' : h.good ? 'To ${h.to}. The last one arrived ${onDay(whenWords(h.last!, lib.now))}' : 'It does not arrive: ${h.words}', bad: h.on && !h.good,
        end: Dot(!h.on ? Health.unknown : h.good ? Health.good : Health.wait), onTap: () async { await panel<void>(context, h.name, (_) => _One(now.care, h, n.events)); await now.again(); }),
      On('plus', 'Add a program', () => _add(context, n, now)),
    ]);
  });
}

class _Add extends StatefulWidget {
  const _Add(this.care, this.events);
  final Care care;
  final List<(String, String)> events;
  @override
  State<_Add> createState() => _AddState();
}

class _AddState extends State<_Add> {
  String form = '', name = '', url = '', key = '';
  late final events = <String>{for (final (id, _) in widget.events) if (const {'recorded', 'record_failed', 'asks', 'disk', 'problem', 'new'}.contains(id)) id};
  String? wrong;
  bool busy = false;

  Future<void> _go() async {
    final f = _forms.firstWhere((f) => f.$1 == form), called = name.trim().isEmpty ? f.$2 : name.trim();
    setState(() { busy = true; wrong = null; });
    try {
      final secret = await widget.care.makeHook(name: called, url: url.trim(), form: form, key: key.trim(), events: events);
      if (mounted) Navigator.pop(context, (called, form == 'plain' ? secret : ''));
    } catch (e) { if (mounted) setState(() { busy = false; wrong = careWhy(e); }); }
  }

  @override
  Widget build(BuildContext context) {
    if (form.isEmpty) return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [for (final f in _forms) On(f.$1 == 'plain' ? 'send' : 'bell', f.$2, () => setState(() => form = f.$1))]);
    final f = _forms.firstWhere((f) => f.$1 == form);
    return Padding(padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Field(f.$3, '', (v) => url = v, keyboard: TextInputType.url, error: wrong), const SizedBox(height: 14),
      if (f.$4.isNotEmpty) ...[Field(f.$4, '', (v) => key = v, hidden: true), const SizedBox(height: 14)],
      Field('Name', f.$2, (v) => name = v), const Over('When', above: 18),
      for (final (id, words) in widget.events) ticked(words, events.contains(id), () => setState(() => events.contains(id) ? events.remove(id) : events.add(id))),
      const SizedBox(height: 18), primaryBusy('Add', busy, _go, icon: null),
    ]));
  }
}

class _One extends StatefulWidget {
  const _One(this.care, this.h, this.events);
  final Care care;
  final Hook h;
  final List<(String, String)> events;
  @override
  State<_One> createState() => _OneState();
}

class _OneState extends State<_One> {
  late bool on = widget.h.on;
  late final events = {...widget.h.events};
  bool busy = false;
  String said = '';
  bool good = true;

  Future<void> _do(Future<void> Function() f) async {
    if (busy) return;
    setState(() { busy = true; said = ''; });
    try { await f(); } catch (e) { said = careWhy(e); good = false; }
    if (mounted) setState(() => busy = false);
  }

  void _set(Map<String, Object> to, VoidCallback here) => _do(() async { await widget.care.changeHook(widget.h, to); here(); });

  @override
  Widget build(BuildContext context) {
    final h = widget.h;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Words('To ${h.to}'), const SizedBox(height: 6),
      Line('bell', 'Send news', said: 'Send news, ${on ? 'on' : 'off'}', end: Toggle(on), onTap: () => _set({'on': !on}, () => on = !on)),
      if (on) for (final (id, words) in widget.events) ticked(words, events.contains(id), () { final to = {...events}; to.contains(id) ? to.remove(id) : to.add(id); _set({'events': [...to]}, () => events..clear()..addAll(to)); }),
      const Rule(8, 8),
      Line('send', 'Send a test', value: busy ? 'One moment' : '', onTap: () => _do(() async { final no = await widget.care.testHook(h); good = no == null; said = no ?? 'It arrived.'; })),
      if (said.isNotEmpty) Semantics(liveRegion: true, child: Text(said, style: type(15, 600, good ? Hue.good : Hue.wait, 21))),
      Line('trash', 'Remove', onTap: () async {
        if (!await askFirst(context, 'No more news to ${h.name}?', 'Its address and what it hears about are deleted.', 'Remove')) return;
        await _do(() => widget.care.dropHook(h));
        if (context.mounted && said.isEmpty) Navigator.pop(context);
      }),
      const SizedBox(height: 14), primary('Done', () => Navigator.pop(context), icon: null),
    ]);
  }
}
