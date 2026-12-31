import 'demo_home.dart';

/// Podcasts that nobody made, for the sample app and the tests (lib/casts.dart). Gives what answers for them, or null for everything else.
Object? Function(String method, Uri at, Object? body) demoCasts(DemoHome home, DateTime now, {bool long = false}) {
  final casts = <Map<String, Object?>>[for (final (i, (name, by, picture, about)) in [
    (long ? 'Rindfleischetikettierungsüberwachungsgespräche' : 'Harbour Talk', long ? 'Arbeitsgemeinschaft der Küstenrundfunkanstalten' : 'Ines Calder', 'still-show.jpg', 'Two people at a harbour talk about boats, tides and those who live from them. A new episode every Monday.'),
    ('The Long Night Train', 'Studio Linden', 'film-10.jpg', 'Stories from the last carriage.'), ('Slow Kitchen', 'Ada Brook', 'show-501.jpg', ''), ('Stars Over the Moor', 'Leo Fenn', 'show-500.jpg', ''), ('Small Machines', '', '', ''),
  ].indexed) {'Id': 'c${i + 1}', 'Name': name, 'Type': 'Folder', 'LectusKind': 'Podcast', 'ChildCount': i == 0 ? 6 : 1, 'Overview': about, 'Studios': [if (by.isNotEmpty) {'Name': by}], 'ImageTags': {if (picture.isNotEmpty) 'Primary': 't'}, 'Picture': picture.isEmpty ? '' : 'assets/demo/$picture'}];
  Map<String, Object?> episode(String id, int cast, String name, int days, int minutes, {String about = '', bool chapters = false}) => {
    'Id': id, 'Name': name, 'Type': 'AudioBook', 'LectusKind': 'PodcastEpisode', 'SeriesId': casts[cast]['Id'], 'SeriesName': casts[cast]['Name'], 'Overview': about, 'Picture': casts[cast]['Picture'], 'ImageTags': casts[cast]['ImageTags'],
    'PremiereDate': '${now.subtract(Duration(days: days)).toIso8601String().substring(0, 10)}T00:00:00.0000000Z', 'RunTimeTicks': minutes * 600000000,
    if (chapters) 'Chapters': [for (final (i, c) in const ['Hello', 'The lock at the canal', 'Letters', 'Until next week'].indexed) {'Name': c, 'StartPositionTicks': i * 6000000000}]};
  const story = 'The old lock was closed for two years. We went there on the morning when the first boat passed it again, and asked the woman who opens it what she did in all that time.';
  final all = [
    episode('e1', 0, long ? 'Donaudampfschifffahrtsgesellschaftskapitänswitwenversicherung und andere Merkwürdigkeiten' : 'The lock opens again', 2, 42, about: story, chapters: true), episode('e7', 1, 'A ticket to nowhere', 3, 31),
    episode('e2', 0, 'What the tide brings', 9, 38, about: 'Things people found on the beach, and one that nobody can explain.'), episode('e8', 2, 'Bread takes a day', 11, 55), episode('e9', 3, 'Winter sky', 12, 24), episode('e10', 4, 'The music box', 14, 19),
    episode('e3', 0, 'Fog', 16, 40), episode('e4', 0, 'The ferryman', 23, 47), episode('e5', 0, 'Ropes and knots', 30, 35), episode('e6', 0, 'How it began', 37, 28)];
  final at = <String, int>{'e7': 11220000000}, done = {'e3', 'e4'}, kept = {'e2'}, here = {'e7', 'e2'}, came = <String, int>{};
  Map<String, Object?> told(Map<String, Object?> m) { final id = m['Id']! as String; return {...m, 'LectusHere': here.contains(id), 'UserData': {'Played': done.contains(id), 'PlaybackPositionTicks': at[id] ?? 0}}; }
  Map<String, Object?> page(Iterable<Map<String, Object?>> l, Map<String, String> q) => {'Items': [for (final m in l.skip(int.tryParse(q['startIndex'] ?? '') ?? 0).take(int.tryParse(q['limit'] ?? '') ?? 500)) told(m)], 'TotalRecordCount': l.length};
  Map<String, Object?>? one(String id) => [...all, ...casts].where((m) => m['Id'] == id).firstOrNull;

  home.answers['GET /v1/library/podcasts'] = (_) => {'podcasts': [for (final c in casts) {'id': c['Id'], 'name': c['Name'], 'url': 'https://example.com/${c['Id']}.xml', 'trouble': ''}]};
  home.answers['POST /v1/library/podcasts'] = (body) {
    final b = body! as Map;
    if (b['url'] case final String url) { casts.add({'Id': 'c${casts.length + 1}', 'Name': 'Notes from the Garden', 'Overview': url, 'ImageTags': const <String, Object>{}, 'Studios': const <Object>[], 'ChildCount': 0}); return {'id': 'c${casts.length}'}; }
    return {'new': 'xmlUrl'.allMatches('${b['opml']}').length};
  };
  for (final c in [...casts]) {
    home.answers['PUT /v1/library/podcasts/${c['Id']}'] = (_) => const <String, Object>{};
    home.answers['DELETE /v1/library/podcasts/${c['Id']}'] = (_) { casts.remove(c); all.removeWhere((m) => m['SeriesId'] == c['Id']); return const <String, Object>{}; };
  }

  return (method, uri, body) {
    final p = uri.pathSegments.skip(1).toList(), q = uri.queryParameters, kinds = (q['includeItemTypes'] ?? '').split(',');
    switch (p) {
      case ['Podcasts', 'Kept']: return page(all.where((m) => kept.contains(m['Id'])), q);
      case ['Audio', final id, 'Keep']: method == 'POST' ? kept.add(id) : kept.remove(id); return {'Kept': method == 'POST'};
      case ['Audio', final id, 'Fetch']:
        final n = here.contains(id) ? 3 : came.update(id, (n) => n + 1, ifAbsent: () => 0);
        if (n >= 3) { here.add(id); return const {'State': 'here'}; }
        return n == 0 ? const {'State': 'waits'} : {'State': 'comes', 'Done': n * 42, 'Of': 100};
      case ['Sessions', 'Playing', final how] when one('${(body as Map?)?['ItemId']}') != null:
        final id = '${(body! as Map)['ItemId']}', t = (body['PositionTicks'] as num).toInt(), l = one(id)!['RunTimeTicks']! as int;
        if (how == 'Stopped' && t > l * .92) { done.add(id); at.remove(id); } else { at[id] = t; }
        return const <String, Object>{};
      case ['UserPlayedItems', final id] when one(id) != null: at.remove(id); method == 'POST' ? done.add(id) : done.remove(id); return const <String, Object>{};
      case ['Items', final id] when one(id) != null: return told(one(id)!);
      case ['Items'] when kinds.contains('PodcastEpisode'):
        final l = [for (final m in all) if ((q['parentId'] ?? m['SeriesId']) == m['SeriesId'] && (q['filters'] == null || at.containsKey(m['Id']))) m];
        return page(q['sortOrder'] == 'Ascending' ? l.reversed : l, q);
      case ['Items'] when kinds.contains('Podcast'): return page(casts, q);
    }
    return null;
  };
}
