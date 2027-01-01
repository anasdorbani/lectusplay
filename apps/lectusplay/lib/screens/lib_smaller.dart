import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../library_admin.dart';
import '../look.dart';
import '../parts.dart';
import 'care_parts.dart';
import 'services.dart';
import 'sign_in.dart' show Turning;

/// "Smaller movies": what Home can do for a device or a connection that needs less (docs/library.md, "`/v1/converter`"). What works by itself is only said.
class SmallerPane extends StatelessWidget {
  const SmallerPane({super.key});

  static const _away = [(0, 'As good as it can be'), (20000000, 'At most Full HD'), (8000000, 'At most HD'), (3000000, 'Small')];
  static const _later = [('night', 'At night'), ('quiet', 'Whenever nobody watches'), ('never', 'Never')];

  @override
  Widget build(BuildContext context) => CarePane<Answer>(every: const Duration(seconds: 3), ask: (c) async => rowOf(await c.home.request('GET', '/v1/converter')), build: (context, a, now) {
    final set = rowOf(a['settings']), report = rowOf(a['report']), getting = rowOf(a['getting']), tools = a['tools'] is Map, testing = a['testing'] == true, gets = getting['on'] == true, chip = report['hardware'] is String && report['hardware'] != 'software' && report['hardware'] != '';
    final words = [for (final w in report['words'] is List ? report['words'] as List : const []) '$w'], most = (set['most_at_once'] as num?)?.toInt() ?? 0, away = (set['most_away'] as num?)?.toInt() ?? 0;
    Future<void> put(Map<String, Object?> s) => now.does((c) => c.home.request('PUT', '/v1/converter', s));
    Future<void> ask(String what) => now.does((c) => c.home.request('POST', '/v1/converter/$what', const <String, Object>{}));
    final (health, name, under, button, press) = gets ? (Health.wait, 'Getting what it needs', '${(((getting['part'] as num?) ?? 0) * 100).round()} of 100', '', 'get')
      : !tools ? (Health.bad, 'Home cannot make movies smaller yet', '${getting['words'] ?? ''}'.isNotEmpty ? '${getting['words']}' : 'It needs FFmpeg, up to 70 MB from the internet.', 'Get it', 'get')
      : testing ? (Health.wait, 'Trying the graphics chip', 'A few seconds', '', 'test')
      : report.isEmpty || report['version'] == null || report['version'] == '' ? (Health.wait, 'Not tried yet', 'Which way is the fastest on this computer?', 'Test', 'test')
      : chip ? (Health.good, 'Uses the graphics chip', 'Several movies at once are no problem.', 'Test again', 'test')
      : (Health.wait, 'Works without the graphics chip', 'One or two movies at once are the most.', 'Test again', 'test');
    return Inside([
      const Words('Home makes a movie smaller only when a device or its connection needs it.'), const SizedBox(height: 18),
      MergeSemantics(child: Row(children: [
        SizedBox(width: 24, child: Center(child: Dot(health))), const SizedBox(width: 16),
        Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, spacing: 3, children: [Text(name, style: type(19, 700, careWhite, 25)), Text(under, style: type(15, 500, Hue.soft, 20))])),
        if (button.isNotEmpty) Padding(padding: const EdgeInsets.only(left: 12), child: Pill(button, () => ask(press))) else const Padding(padding: EdgeInsets.only(left: 12), child: Turning()),
      ])),
      if (tools && !testing) for (final w in words) Padding(padding: const EdgeInsets.only(left: 40, top: 8), child: Words(w, dim: true)),
      const SizedBox(height: 18),
      On('users', 'At the same time', () async {
        final to = await pick(context, 'At the same time', ['As many as it can', for (var i = 1; i <= 8; i++) 'Up to $i'], most == 0 ? 'As many as it can' : 'Up to $most');
        if (to != null) await put({'most_at_once': to.startsWith('Up') ? int.parse(to.split(' ').last) : 0});
      }, value: most == 0 ? 'As many as it can' : 'Up to $most'),
      On('globe', 'Away from home', () async {
        final to = await pick(context, 'Away from home', [for (final (_, n) in _away) n], _name(away));
        if (to != null) await put({'most_away': _away.firstWhere((x) => x.$2 == to).$1});
      }, value: _name(away)),
      On('image', 'Small pictures and chapters', () async {
        final at = '${set['later'] ?? 'night'}', to = await pick(context, 'When may it make them?', [for (final (_, n) in _later) n], _later.where((x) => x.$1 == at).firstOrNull?.$2 ?? '');
        if (to != null) await put({'later': _later.firstWhere((x) => x.$2 == to).$1});
      }, value: _later.where((x) => x.$1 == set['later']).firstOrNull?.$2 ?? ''),
    ]);
  });

  static String _name(int bits) => _away.where((x) => x.$1 == bits).firstOrNull?.$2 ?? 'At most ${(bits / 1e6).round()} Mbit/s';
}
