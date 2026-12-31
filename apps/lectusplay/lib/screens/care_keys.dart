import 'package:material_ui/material_ui.dart';

import '../care.dart';
import '../data.dart';
import '../look.dart';
import '../parts.dart';
import 'care_copies.dart' show Field, primaryBusy;
import 'care_parts.dart';
import 'services.dart';

typedef _Keys = ({List<KeyOf> all, List<(String, String)> rights, String base});

/// Keys for programs at home, so that none of them needs somebody's password.
class KeysPane extends StatelessWidget {
  const KeysPane({super.key});

  Future<void> _make(BuildContext context, _Keys k, CareNow now) async {
    final made = await panel<(String, String)>(context, 'Make a key', (_) => _MakeKey(now.care, k.rights));
    if (made == null || !context.mounted) return;
    await now.again();
    if (!context.mounted) return;
    await panel<void>(context, 'The key for “${made.$1}”', (c) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const Words('Copy it now. It is not shown again.'), const SizedBox(height: 16), ToCopy(made.$2, what: 'Copy the key'), const SizedBox(height: 22), primary('Done', () => Navigator.pop(c), icon: null)]));
  }

  @override
  Widget build(BuildContext context) => CarePane<_Keys>(ask: (c) async { final (all, rights) = await c.keys(); return (all: all, rights: rights, base: await c.home.base()); }, build: (context, k, now) {
    final lib = LibraryOf.of(context);
    String may(KeyOf x) => x.rights.contains('all') ? 'Everything' : [for (final (id, words) in k.rights) if (x.rights.contains(id)) words].join('. ');
    return Inside([
      const Words('A program at home, such as one that switches the lights when a movie begins, asks LectusPlay Home with a key of its own.'),
      const SizedBox(height: 16),
      for (final x in k.all) Two(const Ic('key', color: Hue.soft), x.name, '${may(x)}. ${x.used == null ? 'Never used' : 'Used ${onDay(dayWords(x.used!, lib.now))}'}', button: Round('remove', 'Take back the key for ${x.name}', now.busy ? null : () async {
        if (await askFirst(context, 'Take this key back?', '${x.name} cannot ask any more, from this moment on.', 'Take it back')) await now.does((c) => c.dropKey(x));
      }, color: careClear, inner: 20)),
      On('plus', 'Make a key', () => _make(context, k, now)),
      const Over('For whoever writes the program'),
      ToCopy('${k.base}/v1/openapi', what: 'Copy the address'),
      const SizedBox(height: 10),
      const Words('All calls are described there. The key goes into “Authorization: Bearer”.', dim: true),
    ]);
  });
}

class _MakeKey extends StatefulWidget {
  const _MakeKey(this.care, this.rights);
  final Care care;
  final List<(String, String)> rights;
  @override
  State<_MakeKey> createState() => _MakeKeyState();
}

class _MakeKeyState extends State<_MakeKey> {
  String name = '';
  final may = <String>{'now'};
  String? wrong;
  bool busy = false;

  Future<void> _go() async {
    setState(() { busy = true; wrong = null; });
    try {
      final key = await widget.care.makeKey(name.trim(), may);
      if (mounted) Navigator.pop(context, (name.trim(), key));
    } catch (e) { if (mounted) setState(() { busy = false; wrong = careWhy(e); }); }
  }

  @override
  Widget build(BuildContext context) => Padding(padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
    Field('What is it for?', '', (v) => name = v, error: wrong), const Over('It may', above: 18),
    for (final (id, words) in widget.rights) ticked(words, may.contains(id) || may.contains('all'), () => setState(() => may.contains(id) ? may.remove(id) : may.add(id))),
    const SizedBox(height: 18), primaryBusy('Make the key', busy, _go, icon: null),
  ]));
}
