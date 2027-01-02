import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../look.dart';
import '../parts.dart';

/// A text that came with the app: the terms, or privacy. site/make.py writes them from docs (assets/legal).
class PaperPage extends StatefulWidget {
  const PaperPage(this.name, {super.key});

  /// "terms" or "privacy".
  final String name;
  @override
  State<PaperPage> createState() => _PaperState();
}

/// Headings keep their sign, a table's line becomes a sentence, and of a link its words stay. The same as PaperScreen.java of the TV app.
List<String> paper(String s) {
  String plain(String x) => x.replaceAllMapped(RegExp(r'\[([^\]]+)\]\([^)]+\)'), (m) => m[1]!).replaceAll('**', '');
  return [
    for (final p in s.split(RegExp(r'\n\s*\n'))) if (p.trim().isNotEmpty)
      if (p.startsWith('- ')) ...[for (final l in p.trimRight().split('\n')) '\u2022 ${plain(l.substring(2))}']
      else if (p.startsWith('|')) ...[for (final l in p.trimRight().split('\n').skip(2)) if (l.split('|').map((c) => c.trim()).where((c) => c.isNotEmpty).toList() case [final who, final what, final why]) '\u2022 ${plain('$who: $what. $why.')}']
      else plain(p.trimRight()),
  ];
}

class _PaperState extends State<PaperPage> {
  final roll = ScrollController();
  late final Future<String> text = rootBundle.loadString('assets/legal/${widget.name}.md');
  @override
  void dispose() { roll.dispose(); super.dispose(); }
  void _by(double d) => roll.animateTo((roll.offset + d).clamp(0, roll.position.maxScrollExtent), duration: const Duration(milliseconds: 180), curve: Curves.easeOut);

  @override
  Widget build(BuildContext context) => Scaffold(backgroundColor: const Color(0xFF000000), body: CallbackShortcuts(
    bindings: {
      const SingleActivator(LogicalKeyboardKey.arrowDown): () => _by(160), const SingleActivator(LogicalKeyboardKey.arrowUp): () => _by(-160),
      const SingleActivator(LogicalKeyboardKey.pageDown): () => _by(600), const SingleActivator(LogicalKeyboardKey.pageUp): () => _by(-600),
      const SingleActivator(LogicalKeyboardKey.escape): () => Navigator.of(context).maybePop(),
    },
    child: Focus(autofocus: true, child: SafeArea(child: Align(alignment: Alignment.topCenter, child: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 720), child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Padding(padding: const EdgeInsets.fromLTRB(20, 12, 20, 8), child: Round('left', 'Back', () => Navigator.of(context).maybePop())),
      Expanded(child: FutureBuilder(future: text, builder: (_, s) => SelectionArea(child: ListView(controller: roll, padding: const EdgeInsets.fromLTRB(20, 8, 20, 48), children: [
        for (final p in paper(s.data ?? '')) if (p.startsWith('#')) Padding(padding: EdgeInsets.only(top: p.startsWith('## ') ? 28 : 0), child: Semantics(header: true, child: Text(p.replaceFirst(RegExp('^#+ '), ''), style: type(p.startsWith('## ') ? 20 : 32, 700))))
          else Padding(padding: EdgeInsets.only(top: p.startsWith('\u2022') ? 8 : 12), child: Text(p, style: type(16, 500, Hue.soft, 24))),
      ])))),
    ])))))));
}

void showPaper(BuildContext context, String name) => Navigator.of(context, rootNavigator: true).push(MaterialPageRoute<void>(builder: (_) => PaperPage(name)));
