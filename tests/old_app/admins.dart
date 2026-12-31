// Only this one test: tests/old_app_test.sh puts it behind the beginning of apps/lectusplay/test/home_test.dart of the older version, which has `device`, `film`, `both` and the server.
  test('0.3.0 in a home with several admins and 60 people', () async {
    final http = HttpClient();
    Future<(int, dynamic)> call(String method, String path, String token, [Object? body]) async {
      final q = await http.openUrl(method, Uri.parse('http://${s.at}$path'));
      if (token.isNotEmpty) q.headers.set('Authorization', 'Bearer $token');
      if (body != null) { final b = utf8.encode(jsonEncode(body)); q.contentLength = b.length; q.add(b); }
      final a = await q.close(), t = await a.transform(utf8.decoder).join();
      return (a.statusCode, jsonDecode(t));
    }
    final a = await device(['test']);
    a.savePerson(const Person(id: '0', name: 'Ada', face: 'sofa', color: 'Teal'));
    final m = await film(a, 'metropolis');
    a.save(m.id, true);
    await a.home.join(s.at);
    final code = (await a.home.code()).digits;
    final token = (await call('POST', '/v1/join', '', {'code': code, 'device': {'id': 'ffeeddccbbaa0011', 'name': 'New', 'kind': 'phone'}})).$2['token'] as String;
    Future<Map<String, dynamic>> records() async => {for (final r in (await call('POST', '/v1/sync', token, {'since': 0, 'set': []})).$2['set'] as List) if (r['v'] != null) r['k'] as String: r['v']};
    final now = DateTime.now().millisecondsSinceEpoch;
    expect((await call('POST', '/v1/sync', token, {'since': 0, 'set': [for (var i = 1; i < 60; i++) {'k': 'person|$i', 't': now, 'v': {'name': 'P$i', 'face': 'duke', 'color': 'Red', 'kids': false, 'admin': false}}]})).$1, 200);
    for (final w in ['7', '9']) { expect((await call('PUT', '/v1/admins/$w', token, {'admin': true})).$1, 200); }
    Future<List<dynamic>> admins() async => (await call('GET', '/v1/admins', token)).$2 as List;
    expect(await admins(), ['0', '7', '9']);
    // One that was there, and one that comes new.
    await a.home.sync();
    final b = await device();
    await joinWith(a, b, s);
    for (final d in [a, b]) { expect([d.people.length, d.people.where((p) => p.admin).map((p) => p.id).toList()], [60, ['0']]); }
    // They write: an admin and somebody else get another name, a PIN and limits come, somebody goes, each watches something.
    await until(() => b.services.single.movies > 0, 'its lists');
    a.savePerson(a.people.firstWhere((p) => p.id == '7').but(name: 'Mia'));
    b.savePerson(b.people.firstWhere((p) => p.id == '9').but(name: 'Kim'));
    b.savePerson(b.people.firstWhere((p) => p.id == '30').but(name: 'Ben'));
    a.setPinOf('9', '1234');
    b.removePerson('12');
    b.become('7');
    b.save((await film(b, 'nosferatu')).id, true);
    await both(a, b);
    await both(b, a);
    final r = await records();
    expect(r.keys.where((k) => k.startsWith('person|')).length, 59);
    expect([r['person|7']['name'], r['person|9']['name'], r['person|30']['name'], r['person|0']['name'], r['person|12']], ['Mia', 'Kim', 'Ben', 'Ada', null]);
    expect([r['rule|7'], r['rule|9'], r['pin|9'] != null], [{'admin': true}, {'admin': true}, true]);
    expect([for (final k in r.keys) if (k.startsWith('person|') && r[k]['admin'] == true) k], ['person|0']);
    expect([r.keys.where((k) => k.startsWith('list|7|')).length, r.keys.where((k) => k.startsWith('list|0|')).length], [1, 1]);
    expect([await admins(), a.people.length, b.people.length], [['0', '7', '9'], 59, 59]);
    // The old app hands over: the others stay admins.
    a.handOver('30');
    await both(a, b);
    expect([await admins(), b.people.singleWhere((p) => p.admin).id], [['30', '7', '9'], '30']);
    // The marked one goes in a new app: old ones follow the mark.
    expect((await call('PUT', '/v1/admins/30', token, {'admin': false})).$1, 200);
    await both(a, b);
    expect([await admins(), a.people.singleWhere((p) => p.admin).id, b.people.singleWhere((p) => p.admin).id], [['7', '9'], '7', '7']);
    // After a new start of the old app, too.
    final rev = await call('POST', '/v1/sync', token, {'since': 0, 'set': []});
    await both(a, b);
    expect((await call('POST', '/v1/sync', token, {'since': 0, 'set': []})).$2['rev'], rev.$2['rev']);
    http.close(force: true);
  });
}
