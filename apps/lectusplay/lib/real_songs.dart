part of 'real.dart';

/// Songs on this device, in the queue of lib/real_loads.dart. Words and counts lie beside its list.
class RealKept extends KeptMusic {
  RealKept(this._o, String dir) : _words = Directory('$dir/words'), _file = File('$dir/heard.json') {
    try { if (_file.existsSync()) _heard = {for (final MapEntry(:key, :value) in (jsonDecode(_file.readAsStringSync()) as Map).entries) '$key': {for (final e in (value as Map).entries) '${e.key}': e.value as int}}; } catch (_) { /* a damaged one is begun anew */ }
  }
  final RealDowns _o;
  final Directory _words;
  final File _file;
  Real get _r => _o._r;

  /// Who heard which song how often, that Home does not know yet.
  Map<String, Map<String, int>> _heard = {};
  List<KeptSong> _all = const [];
  Map<String, String> _files = const {};
  final _read = <String, (String, String, KeptAbout)>{};
  String _who = '', _known = '';

  @override
  bool get there => true;
  @override
  List<KeptSong> get all => _who == _r.me.id ? _all : const [];
  @override
  String file(Song s) => _who == _r.me.id && s.file.isEmpty ? _files[s.id] ?? '' : '';

  Map<String, dynamic>? get _home => _r._services.where((s) => s['on'] == true && _Sources._kindOf(s) == 'home').firstOrNull;
  static String _idOf(String key) => key.split(':').skip(2).join(':');

  /// Asks the queue what there is, with everything else of it.
  Future<void> _look(String who, String place) async {
    final l = <KeptSong>[];
    for (final x in await _o._d.songs(who: who)) {
      final id = _idOf(x.key), old = _read[id];
      final a = old != null && old.$1 == x.more && old.$2 == x.picture ? old.$3 : KeptAbout.read(id, x.more, x.picture);
      _read[id] = (x.more, x.picture, a);
      l.add(KeptSong(id: x.id, about: a, song: a.song, state: DownState.values[x.state], part: x.far, bytes: x.bytes.toInt(), waits: x.waits, words: x.words));
    }
    final here = [for (final k in l) if (k.here) k], known = '$who $place ${[for (final k in here) k.id].join(' ')}';
    if (known != _known) {
      final f = await _o._d.songFiles(ids: [for (final k in here) k.id], who: who);
      _files = {for (final (i, k) in here.indexed) if (f[i].isNotEmpty) k.song.id: Uri.file(f[i]).toString()};
      _known = known;
      sound.moved();
    }
    if (_read.length > l.length) { final ids = {for (final k in l) k.song.id}; _read.removeWhere((id, _) => !ids.contains(id)); }
    if (_who == who && _all.isEmpty && l.isEmpty) return;
    _who = who; _all = l;
    notifyListeners();
  }

  @override
  Future<void> want(List<KeptAbout> l) async {
    final s = _home;
    if (l.isEmpty || _r.looking) return;
    if (s == null) throw StateError('Switch LectusPlay Home on under Services first.');
    await _o._d.askSongs(who: _r.me.id, songs: [for (final a in l) loads.LoadSongIn(key: '${s['id']}:1:${a.song.id}', name: a.song.name, more: a.write(), picture: a.picture)]);
    await _o._look();
    unawaited(_fetch([for (final a in l) if (a.song.words) a.song]));
  }

  @override
  Future<void> away(List<KeptSong> l) async {
    for (final k in l) {
      unawaited(_o._net.drop(k.id).catchError((_) {}));
      await _o._d.takeAway(id: k.id, who: _r.me.id);
      try { await _of(k.song).delete(); } on FileSystemException { /* it had none */ }
    }
    await _o._look();
  }

  // ---- words

  File _of(Song s) => File('${_words.path}/${s.id.replaceAll(RegExp('[^0-9A-Za-z]'), '_')}.json');
  Future<void> _fetch(List<Song> l) async {
    for (final s in l) {
      try {
        if (await _of(s).exists()) continue;
        final w = await music.words(s);
        await _words.create(recursive: true);
        await _of(s).writeAsString(jsonEncode([for (final x in w) [x.text, x.at?.inMilliseconds]]));
      } catch (_) { return; /* Home is gone, or the disk is full: the next meeting tries again */ }
    }
  }
  @override
  Future<List<SungLine>> words(Song s) async {
    try {
      return [for (final x in jsonDecode(await _of(s).readAsString()) as List) if (x case [final String t, final int? at]) SungLine(t, at == null ? null : Duration(milliseconds: at))];
    } catch (_) { return const []; }
  }

  // ---- when Home is there again

  bool _meets = false;
  DateTime _met = DateTime(0);

  /// Tells Home what was heard, and learns what became of the playlists, and which songs this person may not have any more.
  Future<void> meet({bool now = false}) async {
    if (_meets || !_r._home.joined || _r._home.away || !now && DateTime.now().difference(_met) < const Duration(hours: 1)) return;
    _meets = true;
    try {
      await _say();
      if (all.isEmpty) return;
      final who = _r.me.id, m = Music(_r._home, () => who), had = {for (final k in all) k.song.id}, there = await m.known([...had]);
      if (who != _r.me.id) return;
      final gone = [for (final k in all) if (!there.contains(k.song.id)) k];
      if (gone.isNotEmpty) await away(gone);
      final own = {for (final l in await m.lists()) l.id: l};
      for (final id in [...lists.keys]) {
        if (who != _r.me.id) return;
        if (own[id] case final l? when l.songs.isNotEmpty) { await listed(id, l.name, l.songs); } else { await drop(ofList(id), list: id); }
      }
      if (ofList(KeptMusic.hearts) case final l when l.isNotEmpty) { final h = await m.loved(); if (who == _r.me.id) await (h.isEmpty ? drop(l, list: KeptMusic.hearts) : listed(KeptMusic.hearts, l.first.about.lists[KeptMusic.hearts]!.$1, h)); }
      _met = DateTime.now();
      unawaited(_fetch([for (final k in all) if (k.song.words) k.song]));
    } catch (_) { /* the next time */ } finally { _meets = false; }
  }

  @override
  void heard(Song s) {
    if (_r.looking) return;
    (_heard[_r.me.id] ??= {}).update(s.id, (n) => n + 1, ifAbsent: () => 1);
    _keep();
  }
  void _keep() { try { _file.writeAsStringSync(jsonEncode(_heard)); } on FileSystemException { /* they are told while the app runs */ } }
  Future<void> _say() async {
    for (final who in [..._heard.keys]) {
      // Nobody of that name lives here any more.
      if (!_r.people.any((p) => p.id == who)) { _heard.remove(who); _keep(); continue; }
      final m = Music(_r._home, () => who), l = _heard[who]!;
      while (l.isNotEmpty) {
        final id = l.keys.first;
        try { await m.wasHeard(id); } on NoHome catch (e) { if (const {'away', 'gone', 'busy', 'network'}.contains(e.code)) rethrow; l[id] = 1; /* a song that is not there any more */ }
        if (l[id]! > 1) { l[id] = l[id]! - 1; } else { l.remove(id); }
        _keep();
      }
      _heard.remove(who); _keep();
    }
  }
}
