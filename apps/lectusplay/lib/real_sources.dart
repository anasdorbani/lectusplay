part of 'real.dart';

/// Jellyfin and Emby, folders, playlist files and links over the core, and the places kept at a media server.
/// Such a service is kept like any other, with one map more: 'other' {kind, server, userId, token, path, mark, links}.
mixin _Sources on Library {
  Real get _lib => this as Real;
  static Map<String, dynamic>? _otherOf(Map<String, dynamic>? s) => (s?['other'] as Map?)?.cast<String, dynamic>();
  static bool _isMedia(Map<String, dynamic>? s) => const {'plex', 'jellyfin', 'emby'}.contains(_otherOf(s)?['kind']);

  /// A TV service: only so many may watch at a time.
  static bool _isTv(Map<String, dynamic> s) => const {null, 'file'}.contains(_otherOf(s)?['kind']);
  static String _kindOf(Map<String, dynamic> s) => _otherOf(s)?['kind'] as String? ?? ((s['playlist'] as String).isEmpty ? 'xtream' : 'm3u');
  static String _aboutOf(Map<String, dynamic> s) => switch (_kindOf(s)) { 'plex' || 'jellyfin' || 'emby' => s['user'] as String, 'folder' || 'file' => _otherOf(s)!['from'] as String? ?? _otherOf(s)!['path'] as String,
    'xtream' when isPortal(s['user'] as String, s['password'] as String) => 'Stalker portal', _ => '' };

  Map<String, dynamic>? _serviceOf(String key) => _lib._services.where((s) => key.startsWith('${s['id']}:')).firstOrNull;

  // ---- for the core

  static String _platform() => kIsWeb ? 'Browser' : switch (Platform.operatingSystem) { 'macos' => 'Mac', 'ios' => 'iPhone', 'windows' => 'Windows', 'android' => 'Android', _ => 'Linux' };
  src.DeviceIn get _device {
    // Made once: a media server lists this app by it, and a new one would sign the old one out.
    final id = (_lib._mine['device'] ??= [for (var i = 0; i < 16; i++) Random.secure().nextInt(256).toRadixString(16).padLeft(2, '0')].join()) as String;
    final host = kIsWeb ? '' : Platform.localHostname;
    return src.DeviceIn(id: id, name: host.isEmpty || host == 'localhost' ? _platform() : host, version: version, all: !kIsWeb && !Platform.isAndroid);
  }

  src.OtherIn? _otherIn(Map<String, dynamic> s) {
    final o = _otherOf(s);
    return o == null ? null : src.OtherIn(kind: o['kind'] as String, server: o['server'] as String? ?? '', userId: o['userId'] as String? ?? '', token: o['token'] as String? ?? '', device: _device, path: o['path'] as String? ?? '',
      links: [for (final l in o['links'] as List? ?? const []) () { final x = Link.of(l as Map); return src.LinkIn(name: x.name, url: x.url, live: x.live); }()]);
  }

  /// macOS lets the app into a chosen folder only after its bookmark was opened; the folder may have been moved meanwhile.
  Future<void> _openFolders() async {
    for (final s in _lib._services) {
      final o = _otherOf(s), mark = o?['mark'] as String? ?? '';
      if (mark.isEmpty) continue;
      final now = await Folders.open(mark);
      if (now != null && now.path.isNotEmpty) { (s['other'] as Map)..['path'] = now.path..['mark'] = now.mark; }
    }
  }

  // ---- adding

  @override
  MediaDoor door() => _Door(src.Door.open(d: _device));
  @override
  String get homeName => src.homeName();

  Stream<List<Step>> _signOther(Source o, int? service) async* {
    final Map<String, dynamic> m;
    final Map<String, dynamic>? old;
    try { (m, old) = await _made(o, service); } on FileSystemException {
      yield const [Step('That did not work', failed: true, note: 'The file could not be read. Choose it again.')];
      return;
    }
    yield* _lib._run({...m, 'id': old?['id'] ?? HomeSync.numberFor(HomeSync.sidOf(m) ?? '', [for (final x in _lib._services) x['id'] as int]), 'on': true}, trying: true);
  }

  /// A folder has nobody to sign in to, and no guide.
  List<Step> _stepsOf(Map<String, dynamic> s, Map<int, Step> steps) {
    final kind = _kindOf(s), first = switch (kind) { 'folder' => ('Looking through the folder', 'Folder'), 'home' => ('Asking LectusPlay Home', 'LectusPlay Home'), 'file' => ('Reading the playlist', 'Playlist'), _ => null };
    return [
      for (final k in steps.keys.toList()..sort())
        if (k == 0 && first != null) Step(steps[0]!.done ? first.$2 : first.$1, done: steps[0]!.done, failed: steps[0]!.failed, note: steps[0]!.note)
        else if (k != 4 || !const {'folder', 'home', 'link'}.contains(kind)) steps[k]!,
    ];
  }

  /// What a new service is kept as, and the one it takes the place of.
  Future<(Map<String, dynamic>, Map<String, dynamic>?)> _made(Source o, int? service) async {
    final m = <String, dynamic>{'addresses': <String>[], 'user': o.user, 'password': '', 'playlist': '', 'other': <String, dynamic>{'kind': o.kind}}, other = m['other'] as Map<String, dynamic>;
    String sid;
    if (o.media) {
      m['addresses'] = <String>{o.address, ...o.ways}.toList();
      m['address'] = o.address;
      m['who'] = me.id;
      other.addAll({'server': o.server, 'userId': o.userId, 'token': o.token});
      sid = '${o.kind == 'plex' ? 'plex' : 'jellyfin'}\n${o.server}\n${o.userId}';
    } else if (o.kind == 'folder') {
      other.addAll({'path': o.path, if (o.mark.isNotEmpty) 'mark': o.mark});
      sid = 'folder\n${o.path}';
    } else if (o.kind == 'home') {
      sid = 'folder\n${src.homeId()}';
    } else if (o.kind == 'file') {
      other.addAll({'from': o.path, 'path': await _copied(o.path)});
      sid = 'm3u\nfile:${o.path}';
    } else {
      other['links'] = [for (final l in o.links) l.json];
      sid = 'link';
    }
    m['sid'] = sid == 'link' ? 'link' : src.sid(of: sid);
    final old = _lib._services.where((s) => service != null ? s['id'] == service : s['sid'] == m['sid']).firstOrNull;
    // The same server from another place, such as from outside: both addresses lead there.
    if (o.media && old != null && _otherOf(old)?['server'] == o.server) m['addresses'] = <String>{o.address, ...o.ways, if (o.kind != 'plex') ...(old['addresses'] as List).cast<String>()}.toList();
    final names = {for (final s in _lib._services) if (!identical(s, old)) s['name']};
    m['name'] = old?['name'] ?? (names.contains(o.name) && o.user.isNotEmpty ? '${o.name}, ${o.user}' : o.name);
    return (m, old);
  }

  /// A playlist file is copied: it may be on a stick, and a phone gives it only once.
  Future<String> _copied(String from) async {
    final dir = await Directory('${_lib._file.parent.path}/playlists').create(recursive: true), to = File('${dir.path}/${src.linkId(url: from)}.m3u');
    if (from != to.path) {
      final part = await File(from).copy('${to.path}.part');
      await part.rename(to.path);
    }
    return to.path;
  }

  /// Before an update: the file where it was chosen may be a newer one.
  Future<void> _fetchFile(Map<String, dynamic> s) async {
    final o = _otherOf(s);
    if (o?['kind'] != 'file') return;
    try { await _copied(o!['from'] as String); } on FileSystemException { /* the copy is still good */ }
  }

  @override
  List<Link> get links => [for (final s in _lib._services) if (_kindOf(s) == 'link') for (final l in _otherOf(s)!['links'] as List) Link.of(l as Map)];
  @override
  Future<void> keepLink(Link link, {bool on = true}) async {
    final l = [for (final x in links) if (x.url != link.url) x, if (on) link], all = _lib._mine['services'] as List;
    final (m, old) = await _made(Source.links(l), null);
    if (old == null) {
      if (!on) return;
      all.add({...m, 'id': HomeSync.numberFor(HomeSync.sidOf(m) ?? '', [for (final x in all.cast<Map>()) x['id'] as int]), 'on': true, 'updated': now.millisecondsSinceEpoch});
    } else if (l.isEmpty) {
      return remove(old['id'] as int);
    } else {
      old['other'] = m['other'];
    }
    _lib._keep();
    await _lib._tell();
  }

  @override
  Future<Playing> openLink(Link link) async {
    final s = _lib._services.where((s) => s['on'] == true && _kindOf(s) == 'link').firstOrNull;
    if (s == null || !links.any((l) => l.url == link.url)) return super.openLink(link);
    final key = '${s['id']}:${link.live ? 0 : 1}:${src.linkId(url: link.url)}';
    try {
      if (!link.live) return await open(item: await item(key));
      if ((await channels()).where((c) => c.id == key).firstOrNull case final c?) return await open(channel: c);
    } catch (_) { /* then as it is */ }
    return super.openLink(link);
  }

  /// What was given to add it, without the key: for signing in again or choosing again. Null for a TV service or a playlist link.
  static Source? _sourceOf(Map<String, dynamic>? s) {
    final o = _otherOf(s);
    return switch (o?['kind']) {
      'plex' || 'jellyfin' || 'emby' => Source.media(MediaPlaceOf(address: s!['address'] as String? ?? (s['addresses'] as List).first as String, id: o!['server'] as String, name: s['name'] as String, emby: o['kind'] == 'emby', plex: o['kind'] == 'plex'), MediaPassOf(s['user'] as String, o['userId'] as String, '')),
      'folder' => Source.folder(o!['path'] as String),
      'home' => Source.home(s!['name'] as String),
      'file' => Source.file(o!['from'] as String? ?? o['path'] as String),
      'link' => Source.links([for (final l in o!['links'] as List) Link.of(l as Map)]),
      _ => null,
    };
  }

  // ---- playing

  /// Without [tell] its server hears nothing of it: what comes with a film has no place that is kept.
  Extras? _extras(PlayOut p, String key, {bool tell = true}) {
    final m = p.more, s = _serviceOf(key), home = s != null && _kindOf(s) == 'home', t = m?.timeline;
    if (m == null) return null;
    return Extras(
      subtitles: [for (final s in m.subtitles) BesideOf(s.url, language: s.language, name: s.name)], chapters: [for (final c in m.chapters) (c.ms.toInt(), c.name)], stills: [for (final c in m.chapters) if (c.picture.isNotEmpty) (c.ms.toInt(), c.picture)],
      timeline: t == null ? null : Timeline(sheets: t.sheets, width: t.width, height: t.height, across: t.across, down: t.down, every: t.every.toInt(), count: t.count),
      bits: m.bits.toInt(), high: m.high, makes: m.makes, converted: m.session?.converted ?? false, why: m.why, who: home ? 'Home' : 'your server', session: m.session, tell: tell && s != null && (home || _isMine(s))); // Home only wants to know what plays now
  }

  /// The places at the server are those of the person who signed in there.
  bool _isMine(Map<String, dynamic>? s) => s != null && (s['who'] ?? '0') == me.id;

  late final served = Served((session, what, ms, paused) => src.tell(core: _lib._core, session: session as src.SessionOut, what: what, at: PlatformInt64Util.from(ms), paused: paused));

  // ---- places and marks, from the server

  final _asked = <int, DateTime>{};

  /// Folders are looked at again, and media servers are asked for places: both without a word, whenever the app comes to the front.
  Future<void> _refreshSources() async {
    for (final s in [..._lib._services]) {
      final id = s['id'] as int;
      if (s['on'] != true || _lib._running.contains(id)) continue;
      if (_kindOf(s) == 'home') {
        // It says by itself when films came; without a library it cannot.
        if (!kIsWeb && (s['shelf'] == null || _shelf != 0 && s['shelf'] != _shelf)) await _readAgain(s);
      } else if (_kindOf(s) == 'folder') {
        await _readAgain(s);
      } else if (_isMedia(s)) {
        await _fetchPlaces(s, all: !_asked.containsKey(id));
      }
    }
  }

  /// Its list again, without a word. False when it cannot be read now.
  Future<bool> _readAgain(Map<String, dynamic> s) async {
    final number = _kindOf(s) == 'home' ? _shelf : 0;
    final bool other;
    try { other = await src.lookAgain(core: _lib._core, service: s['id'] as int); } catch (_) { return false; }
    if (number != 0) s['shelf'] = number;
    if (other) { s['updated'] = now.millisecondsSinceEpoch; await _lib._again(); }
    if (other || number != 0) _lib._keep();
    return true;
  }

  /// The number of the library of LectusPlay Home, as it said last, and whether its list is being read.
  int _shelf = 0;
  bool _reading = false;

  /// Films came or went at Home, or are known better. While it looks through its folders that is all the time, so the list is read now and then.
  Future<void> _films(int number) async {
    _shelf = number;
    if (_reading) return;
    _reading = true;
    var failed = 0;
    try {
      while (true) {
        final read = _shelf;
        var waits = false;
        for (final s in [..._lib._services]) {
          if (s['on'] != true || _kindOf(s) != 'home' || s['shelf'] == read) continue;
          if (kIsWeb) { await _lib._again(); continue; } // Home has read it itself
          if (_lib._running.contains(s['id'])) {
            waits = true;
          } else if (s['updated'] != null) {
            // Home may be busy for a moment. When it is away for longer, the app asks again once it is back or in front.
            if (!await _readAgain(s) && ++failed < 6) waits = true;
          } else { // nothing was there the first time: a new Home was still looking through its folders
            await _lib.update(s['id'] as int).drain<void>().catchError((_) {});
            if (s['updated'] == null && ++failed < 6) waits = true;
          }
        }
        if (!waits && _shelf == read) return;
        await Future<void>.delayed(const Duration(seconds: 5));
      }
    } finally { _reading = false; }
  }

  /// With [all] what is not there any more goes away here as well.
  Future<void> _fetchPlaces(Map<String, dynamic> s, {bool all = false}) async {
    if (!_isMine(s)) return;
    final id = s['id'] as int;
    final List<src.SeenOut> l;
    try { l = await src.seen(core: _lib._core, service: id, all: all); } catch (_) { return; }
    if (all) _asked[id] = now;
    if (!_isMine(s) || !_lib._services.contains(s)) return;
    final h = _lib._history, cleared = s['cleared'] as int? ?? 0, by = <String, List<src.SeenOut>>{};
    var any = false;
    for (final x in l) { by.putIfAbsent(x.title.key, () => []).add(x); }
    for (final e in by.entries) {
      final seen = [for (final x in e.value) if (!x.next && x.when.toInt() > cleared) x]..sort((a, b) => b.when.toInt().compareTo(a.when.toInt())), next = e.value.where((x) => x.next).firstOrNull;
      if (seen.isEmpty) continue;
      final last = seen.first, old = h[e.key] as Map?, item = _lib._item(last.title), parts = <String, dynamic>{...?old?['parts'] as Map?};
      for (final x in seen) { if (x.episode case final p?) parts['${p.season}x${p.number}'] = x.done ? 1 : x.length.toInt() > 0 ? (x.at.toInt() / x.length.toInt()).clamp(0, 1).toDouble() : 0; }
      Map<String, dynamic> episode(EpisodeOut p) => {'id': p.id, 'season': p.season, 'number': p.number, 'name': p.name.isEmpty ? 'Episode ${p.number}' : p.name, 'picture': p.picture};
      final m = <String, dynamic>{...Real._card(item), if ((old?['wide'] as String? ?? '').isNotEmpty) 'wide': old!['wide'], 'at': last.at.toInt(), 'length': last.length.toInt(), 'when': last.when.toInt(), 'version': '${old?['version'] ?? ''}'.startsWith(last.version) ? old!['version'] : last.version, 'parts': parts, 'done': last.done, 'srv': true,
        if (last.episode case final p?) 'episode': episode(p)};
      if (last.done && next?.episode != null) m..['at'] = 0..['length'] = next!.length.toInt()..['done'] = false..['episode'] = episode(next.episode!);
      // What was watched here later than that counts; only the marks of the other episodes come in. The clocks of both may differ a little.
      final mine = (old?['when'] as int? ?? 0) > last.when.toInt() + 5000;
      final to = mine ? <String, dynamic>{...old!.cast<String, dynamic>(), 'parts': {...parts, ...?old['parts'] as Map?}, 'srv': true} : m;
      if (jsonEncode(to) != jsonEncode(old)) { h[e.key] = to; any = true; }
    }
    if (all) {
      final gone = [for (final e in h.entries) if ('${(e.value as Map)['version'] ?? e.key}'.startsWith('$id:') && (e.value as Map)['srv'] == true && !by.containsKey(e.key)) e.key];
      gone.forEach(h.remove);
      any = any || gone.isNotEmpty;
    }
    if (any) { _lib._keep(); notifyListeners(); }
  }

  // ---- places and marks, to the server

  Future<void> _telling = Future.value();

  /// The server's own key of a title is that of one of its versions, as another service can stand for it.
  void _toServer(Iterable<String?> keys, Future<void> Function(String key) what) {
    final key = keys.nonNulls.where((k) { final s = _serviceOf(k); return _isMedia(s) && _isMine(s); }).firstOrNull;
    if (key != null) _telling = _telling.then((_) => what(key)).catchError((_) {}); // it is right here all the same, and the next look brings both together
  }

  void _marked(Item i, bool done, List<Episode> episodes) => _toServer([i.id, (_lib._history[i.id] as Map?)?['version'] as String?, for (final v in i.versions) v.id], (key) async {
    if (episodes.isEmpty) return src.mark(core: _lib._core, key: key, episode: '', done: done);
    final own = key == i.id ? null : await _lib._all(key);
    for (final e in episodes) {
      final id = own == null ? e.id : own.where((x) => x.season == e.season && x.number == e.number).firstOrNull?.id;
      if (id != null) await src.mark(core: _lib._core, key: key, episode: id, done: done);
    }
  });

  /// [was] is what the history had of it.
  void _forgotten(String key, Map? was) => _toServer([was?['version'] as String?, key], (key) async {
    final e = (was?['episode'] as Map?)?['id'] as String? ?? '';
    if (was?['done'] == true && e.isEmpty) return src.mark(core: _lib._core, key: key, episode: '', done: false);
    return src.forget(core: _lib._core, key: key, episode: e);
  });

  /// What the server knows from before is not brought back.
  void _cleared([int? service]) { for (final s in _lib._services) { if (_isMedia(s) && (service == null || s['id'] == service)) s['cleared'] = now.millisecondsSinceEpoch; } }

  /// Signs this device out at the server, when nobody here needs it any more.
  void _left(Map<String, dynamic>? s) { if (_isMedia(s)) src.leave(service: _otherIn(s!)!, address: s['address'] as String? ?? (s['addresses'] as List).first as String).ignore(); }
}

/// The core's way in, with plain sentences for what goes wrong.
class _Door implements MediaDoor {
  _Door(this._d);
  final src.Door _d;
  static const udp = 7359, port = 8096;
  static MediaPlaceOf _of(src.MediaPlace p) => MediaPlaceOf(address: p.address, id: p.id, name: p.name, version: p.version, emby: p.emby, plex: p.plex);
  static src.MediaPlace _to(MediaPlaceOf p) => src.MediaPlace(address: p.address, id: p.id, name: p.name, version: p.version, emby: p.emby, plex: p.plex);
  static MediaPassOf _pass(src.MediaPass p) => MediaPassOf(p.user, p.userId, p.token);

  @override
  Stream<MediaPlaceOf> find() async* {
    if (alone) return;
    var own = <String>[];
    if (!kIsWeb) try { own = [for (final n in await NetworkInterface.list(type: InternetAddressType.IPv4)) for (final a in n.addresses) a.address]; } catch (_) { /* then only by its shout */ }
    // An iPhone needs a permission of Apple for asking everybody at once.
    yield* _d.find(own: own, shout: !kIsWeb && Platform.isIOS ? 0 : udp, port: port).map(_of);
  }

  @override
  Future<MediaPlaceOf> look(String address) async => _of(await _d.look(address: address));
  @override
  Future<List<MediaPersonOf>> people(MediaPlaceOf place) async => [for (final p in await _d.people(place: _to(place))) MediaPersonOf(p.name, picture: p.picture, password: p.password)];
  @override
  Future<MediaPassOf> signIn(MediaPlaceOf place, String name, String password) async => _pass(await _d.signIn(place: _to(place), name: name, password: password));
  @override
  Future<bool> quickThere(MediaPlaceOf place) => _d.quickThere(place: _to(place));
  @override
  Future<String> quickStart(MediaPlaceOf place) => _d.quickStart(place: _to(place));
  @override
  Future<MediaPassOf?> quickWait(MediaPlaceOf place) async => switch (await _d.quickWait(place: _to(place))) { final p? => _pass(p), _ => null };
  @override
  Future<String> plexStart() => _d.plexStart();
  static List<MediaPersonOf> _people(List<src.MediaPerson> l) => [for (final p in l) MediaPersonOf(p.name, picture: p.picture, password: p.password)];
  @override
  Future<List<MediaPersonOf>?> plexWait() async => switch (await _d.plexWait()) { final l? => _people(l), _ => null };
  @override
  Future<List<PlexServerOf>> plexServers({int? person, String pin = ''}) async => [for (final s in await _d.plexServers(person: person, pin: pin)) PlexServerOf(_of(s.place), _pass(s.pass), ways: s.addresses)];
  @override
  void stop() => _d.stop();
}
