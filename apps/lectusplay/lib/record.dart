import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';
import 'package:wakelock_plus/wakelock_plus.dart';

import 'data.dart';
import 'engine.dart';
import 'limits.dart';
import 'live_data.dart';
import 'rust/api/live.dart' show freeBytes;

/// A programme to record or to be told about, or a recording that is there.
class Plan {
  Plan({required this.id, required this.record, required this.channel, required this.title, required this.start, required this.stop, this.state = 'wait', this.file = '', this.bytes = 0, this.note = '', this.at = 0, this.rings = 0});
  final int id;

  /// Or only a reminder.
  final bool record;
  final Channel channel;
  final String title;
  DateTime start, stop;

  /// 'wait', 'now', 'done' or 'failed'.
  String state, file, note;
  int bytes;

  /// Where watching it stopped, in seconds.
  int at;

  /// When the system tells of a reminder, by its clock; 0 until that is known (lib/bells.dart).
  int rings;
  bool get coming => state == 'wait' || state == 'now';
  bool get running => state == 'now';

  Plan.from(Map<String, dynamic> m) : this(id: m['id'] as int, record: m['record'] as bool, title: m['title'] as String, start: DateTime.fromMillisecondsSinceEpoch(m['start'] as int), stop: DateTime.fromMillisecondsSinceEpoch(m['stop'] as int),
    state: m['state'] as String, file: m['file'] as String, bytes: m['bytes'] as int, note: m['note'] as String, at: m['at'] as int? ?? 0, rings: m['rings'] as int? ?? 0,
    channel: Channel(id: m['channel'] as String, name: m['name'] as String, number: m['number'] as int? ?? 0, logo: m['logo'] as String? ?? '', color: m['color'] as int? ?? 0xFF3B4F8F));
  Map<String, dynamic> toJson() => {'id': id, 'record': record, 'title': title, 'start': start.millisecondsSinceEpoch, 'stop': stop.millisecondsSinceEpoch, 'state': state, 'file': file, 'bytes': bytes, 'note': note, 'at': at, if (rings > 0) 'rings': rings,
    'channel': channel.id, 'name': channel.name, 'number': channel.number, 'logo': channel.logo, 'color': channel.color};
}

/// Reminders and recordings, for as long as the app is open.
///
/// A recording holds the one connection of its channel. Who watches that channel gets the picture from the recording, over this device's own loopback,
/// so nothing asks the service twice. Anything else that would be one screen too many is refused with a plain sentence.
class Plans extends ChangeNotifier {
  Plans({this.lib, this.file, this.folder, this.free = _free});
  final Library? lib;

  /// Where the list is kept. Without it nothing outlasts the app.
  final File? file;

  /// Where recordings go; without it there are none, as on an iPhone, which stops an app that is not in front.
  final Directory? folder;
  final Future<int> Function(String folder) free;

  static const _android = MethodChannel('lectusplay/record');

  /// So much stays free on the disk, and so much longer than planned it records.
  static const spare = 300 << 20, extra = Duration(minutes: 3);

  final List<Plan> all = [];
  final _jobs = <int, Recording>{};

  /// Something to say to the viewer: a programme begins, or a recording soon needs the screen that is in use.
  final word = ValueNotifier<Plan?>(null);
  final _said = <int>{};
  Timer? _clock;
  bool _gone = false;
  DateTime get _now => lib?.now ?? DateTime.now();
  bool get canRecord => folder != null && switch (lib) { final Limits l => l.mayRecord, _ => true };

  /// Without those of channels that are hidden from who watches.
  List<Plan> get shown => [for (final p in all) if (mayName(p.channel)) p];
  bool mayName(Channel c) => switch (lib) { final Limits l => l.mayName(c.id), _ => true };
  Iterable<Recording> get running => _jobs.values;

  static Future<int> _free(String folder) async { try { return (await freeBytes(folder: folder)).toInt(); } catch (_) { return -1; } }

  static Future<Plans> start(Library lib, Directory dir) async {
    final p = Plans(lib: lib, file: File('${dir.path}/recordings.json'), folder: await place());
    await p.read();
    return p;
  }

  /// A folder people find: Videos on a computer, Movies on an Android phone.
  static Future<Directory?> place() async {
    if (kIsWeb || Platform.isIOS) return null;
    final home = Platform.environment['HOME'] ?? '', tries = <String>[];
    if (Platform.isLinux) {
      try { tries.add('${(await Process.run('xdg-user-dir', ['VIDEOS'])).stdout}'.trim()); } on ProcessException { /* not every desktop has it */ }
      tries.add('$home/Videos');
    } else if (Platform.isMacOS) { tries.add('$home/Movies'); }
    else if (Platform.isWindows) { tries.add('${Platform.environment['USERPROFILE']}\\Videos'); }
    else { tries.add('/storage/emulated/0/Movies'); }
    try { if (Platform.isAndroid) { if ((await getExternalStorageDirectory())?.path case final p?) tries.add(p); } } catch (_) {}
    try { tries.add((await getApplicationDocumentsDirectory()).path); } catch (_) { /* Linux without xdg-user-dirs has none */ }
    for (final t in tries.where((t) => t.isNotEmpty && t != home)) {
      final d = Directory('$t${Platform.pathSeparator}LectusPlay');
      try {
        final had = await d.exists();
        await d.create(recursive: true);
        final f = File('${d.path}${Platform.pathSeparator}LectusPlay.ts'); // Android lets only films into Movies
        await f.writeAsString('');
        await f.delete();
        if (!had) await d.delete();                                 // it is made again with the first recording
        return d;
      } on FileSystemException { continue; }
    }
    return null;
  }

  Future<void> read() async {
    try { if (await file?.exists() ?? false) all.addAll([for (final m in jsonDecode(await file!.readAsString()) as List) Plan.from(m as Map<String, dynamic>)]); } catch (_) { all.clear(); }
    // What ran when the app was closed goes on, or was cut short.
    for (final p in all.where((p) => p.running)) {
      if (p.stop.difference(_now) > const Duration(minutes: 1) && folder != null) { p.state = 'wait'; continue; }
      final f = File(p.file), n = p.file.isNotEmpty && await f.exists() ? await f.length() : 0;
      p..bytes = n..state = n > 0 ? 'done' : 'failed'..note = 'Cut short';
      if (n > 0) { final end = await f.lastModified(); if (end.isBefore(p.stop) && end.isAfter(p.start)) p.stop = end; }
    }
    if (all.any((p) => p.record && p.coming)) await _open();
    _changed();
    look();
  }

  Future<void> _writing = Future.value();
  Future<void> settled() => _writing;
  void _changed() {
    if (_gone) return;
    if (file case final f?) {
      final text = jsonEncode(all);
      _writing = _writing.then((_) async { final part = File('${f.path}.part'); await part.writeAsString(text, flush: true); await part.rename(f.path); }).catchError((_) {});
    }
    if (lib case final Limits l) l.planned({for (final p in all) p.channel.id, ?word.value?.channel.id});
    final busy = all.any((p) => p.coming);
    if (busy) { _clock ??= Timer.periodic(const Duration(seconds: 5), (_) => look()); } else { _clock?.cancel(); _clock = null; }
    notifyListeners();
  }

  @override
  void dispose() {
    _gone = true;
    _clock?.cancel();
    for (final j in _jobs.values) { j.stop(); }
    unawaited(_door?.close(force: true));
    word.dispose();
    super.dispose();
  }

  // ---- planning
  Plan? of(Channel c, Programme p) => all.where((x) => x.coming && x.channel.id == c.id && !x.start.isAfter(p.end) && x.title == p.name && (x.running || x.start == p.start)).firstOrNull;
  bool reminded(Channel c, Programme p) => of(c, p)?.record == false;
  bool planned(Channel c, Programme p) => of(c, p)?.record == true;

  /// The recording that runs on this channel now.
  Plan? recording(Channel c) => _jobs.values.where((j) => j.plan.channel.id == c.id).firstOrNull?.plan;

  void remind(Channel c, Programme p, bool on) {
    final had = of(c, p);
    if (!on) { if (had != null && !had.record) { all.remove(had); _changed(); } return; }
    if (had != null) return;
    all.add(Plan(id: _id, record: false, channel: c, title: p.name, start: p.start, stop: p.end));
    _changed();
  }

  /// The guide has it at another time now. Two reminders of one programme become one.
  void move(Plan p, DateTime start, DateTime stop) {
    if (!all.contains(p)) return;
    if (all.any((x) => !identical(x, p) && x.coming && x.channel.id == p.channel.id && x.title == p.title && x.start == start)) { all.remove(p); } else { p..start = start..stop = stop..rings = 0; }
    _changed();
  }

  /// Writes the list again, after something in it was changed from outside.
  void keep() => _changed();

  /// Now, or when it is on. Without a programme it goes on for three hours, or until somebody stops it.
  Future<void> record(Channel c, [Programme? p]) async {
    if (!canRecord || recording(c) != null || p != null && planned(c, p)) return;
    await _open();
    if (p != null) all.removeWhere((x) => x.state == 'wait' && x.channel.id == c.id && x.start == p.start);
    final now = _now, plan = Plan(id: _id, record: true, channel: c, title: p?.name ?? c.name, start: p?.start ?? now, stop: p?.end.add(extra) ?? now.add(const Duration(hours: 3)));
    all.add(plan);
    _changed();
    if (!plan.start.isAfter(now)) await _begin(plan);
  }

  int get _id => all.fold(0, (a, p) => math.max(a, p.id)) + 1;

  /// Ends a recording, or takes back what was planned.
  Future<void> cancel(Plan p) async {
    final j = _jobs[p.id];
    if (j != null) return j.stop();
    if (p.state == 'wait') { all.remove(p); _changed(); }
  }

  Future<void> delete(Plan p) async {
    await cancel(p);
    if (p.file.isNotEmpty) { try { await File(p.file).delete(); } on FileSystemException { /* somebody was faster */ } }
    all.remove(p);
    _changed();
  }

  /// What is due.
  void look() {
    final now = _now;
    for (final p in all.where((p) => p.state == 'wait').toList()) {
      if (!p.record) {
        if (p.start.isAfter(now)) continue;
        all.remove(p);
        if (p.stop.isAfter(now)) word.value = p;
        _changed();
      } else if (!p.stop.isAfter(now)) {
        p..state = 'failed'..note = 'LectusPlay was not open';
        _changed();
      } else if (!_jobs.containsKey(p.id)) {
        if (!p.start.isAfter(now.add(const Duration(seconds: 10)))) { _begin(p); }
        else if (!p.start.isAfter(now.add(const Duration(seconds: 70))) && _inTheWay(p.channel) && _said.add(p.id)) { word.value = p; }
      }
    }
  }

  // ---- one connection
  static String _service(String id) => id.split(':').first;
  int _room(String id) { final l = lib, n = l is LiveLibrary ? (l as LiveLibrary).screens(id) : 0; return n < 1 ? 1 : n; }
  int _held(String id) => _jobs.values.where((j) => _service(j.plan.channel.id) == _service(id)).length;

  /// What plays now has the screen that a recording of [c] needs.
  bool _inTheWay(Channel c) {
    final s = deck.playing, id = s?.item?.id ?? s?.channel?.id;
    return s != null && s.url.startsWith('http') && !_mine(s.url) && id != null && id != c.id && _service(id) == _service(c.id) && _held(c.id) + 1 >= _room(c.id);
  }

  /// The recorder itself asks for its channel just now.
  bool asking = false;

  /// Everything that wants to play asks here first: the recording's own picture for its channel, null when it may ask the service, and a sentence when that would be one screen too many.
  /// [again] is something from the past of the channel: another picture than the one that is recorded.
  Playing? instead(String id, {Channel? channel, bool again = false}) {
    if (asking) return null;
    final j = again || channel == null ? null : _jobs.values.where((j) => j.plan.channel.id == channel.id).firstOrNull;
    if (j != null) return j.playing(channel!);
    if (_held(id) > 0 && _held(id) >= _room(id)) {
      final n = _room(id), c = _jobs.values.firstWhere((j) => _service(j.plan.channel.id) == _service(id)).plan.channel;
      throw StateError('${mayName(c) ? c.name : 'Another channel'} is being recorded, and your TV service allows ${n == 1 ? 'one screen' : '$n screens'}. Stop the recording to watch something else.');
    }
    return null;
  }

  Future<Playing> _source(Channel c) { asking = true; try { return lib!.open(channel: c); } finally { asking = false; } }

  /// A service needs a moment to see that a connection was closed.
  static const _breath = Duration(milliseconds: 500);

  Future<void> _begin(Plan p) async {
    if (_jobs.containsKey(p.id) || _gone) return;
    if (_held(p.channel.id) >= _room(p.channel.id)) {
      p..state = 'failed'..note = 'Another recording had your ${_room(p.channel.id) == 1 ? 'only screen' : 'last screen'}';
      return _changed();
    }
    final stop = _inTheWay(p.channel), j = _jobs[p.id] = Recording(this, p);
    p..state = 'now'..note = '';
    if (p.start.isBefore(_now) && p.file.isEmpty) p.start = _now;     // joined half way
    _changed();
    // Who watches this channel goes on watching it through the recording. Something else makes room.
    final s = deck.playing;
    if (s != null && s.live && s.channel?.id == p.channel.id) { deck.play(j.playing(s.channel!)); } else if (stop) { word.value = p; deck.close(); }
    if (s != null) { await deck.quiet(); await Future<void>.delayed(_breath); }
    if (!j.over) await _awake(p.title);
    await j.run();
    _jobs.remove(p.id);
    if (_jobs.isEmpty) await _awake(null);
    _changed();
    // Whoever watched it through the recording gets the channel itself.
    if (!_gone && deck.playing?.url == j.url && deck.playing?.live == true) { try { await Future<void>.delayed(_breath); final n = await lib!.open(channel: p.channel); if (deck.playing?.url == j.url) deck.play(n); } catch (_) {} }
  }

  /// The device stays awake while something is recorded; on Android the app may also go to the background.
  Timer? _up;
  Future<void> _awake(String? title) async {
    try {
      if (Platform.isAndroid) { await _android.invokeMethod<void>(title == null ? 'off' : 'on', title); return; }
      _up?.cancel(); _up = null;
      if (title != null) { await WakelockPlus.enable(); _up = Timer.periodic(const Duration(seconds: 30), (_) => unawaited(WakelockPlus.enable().catchError((_) {}))); }
      else if (deck.engine?.playing != true) { await WakelockPlus.disable(); }
    } catch (_) { /* then it stays awake as long as the system likes */ }
  }

  // ---- giving the picture to the player
  HttpServer? _door;
  final _secret = List.generate(16, (_) => math.Random.secure().nextInt(256).toRadixString(16).padLeft(2, '0')).join();
  Future<void> _open() async {
    if (_door != null) return;
    _door = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    _door!.listen((q) async {
      final path = q.uri.pathSegments, j = path.length == 2 && path[0] == _secret ? _jobs[int.tryParse(path[1])] : null;
      try {
        if (j == null) { q.response.statusCode = 404; } else {
          q.response..headers.contentType = ContentType('video', 'mp2t')..bufferOutput = false;
          await q.response.addStream(j.from(q.uri.queryParameters['from'] == '0' ? 0 : math.max(0, j.plan.bytes - (3 << 20)) ~/ OneClock.packet * OneClock.packet));
        }
      } catch (_) { /* the player went away */ }
      try { await q.response.close(); } catch (_) {}
    });
  }

  bool _mine(String url) => url.contains(_secret);

  // ---- watching a recording
  /// From where it stopped. One that still runs plays from its start.
  Playing play(Plan p, {bool fromStart = false}) => p.running
    ? Playing('${_jobs[p.id]!.url}?from=0', title: p.title, note: p.channel.name)
    : Playing(Uri.file(p.file).toString(), title: p.title, note: p.channel.name, from: Duration(seconds: fromStart ? 0 : p.at));

  void watched(Playing s, Duration at, Duration length) {
    final p = all.where((p) => !p.running && p.file.isNotEmpty && Uri.file(p.file).toString() == s.url).firstOrNull;
    if (p == null || length.inSeconds < 1) return;
    p.at = at.inSeconds / length.inSeconds > .95 || at.inSeconds < 20 ? 0 : at.inSeconds;
    _changed();
  }
}

/// The plans of the app. Before the start, and in tests, one that keeps nothing.
Plans plans = Plans();

class _Full implements Exception { const _Full(); }

/// One recording at work: the only one who asks the service for this channel while it runs.
class Recording {
  Recording(this.plans, this.plan);
  final Plans plans;
  final Plan plan;
  final _news = StreamController<void>.broadcast();
  final _clock = OneClock();
  HttpClient? _http;
  bool over = false;
  Completer<void> _rest = Completer();
  final _end = Completer<void>();
  String get url => 'http://127.0.0.1:${plans._door!.port}/${plans._secret}/${plan.id}';
  Playing playing(Channel c) => Playing(url, title: c.name, live: true, channel: c);

  Future<void> stop() { over = true; _http?.close(force: true); if (!_rest.isCompleted) _rest.complete(); return _end.future; }

  /// The line is cut, as services do.
  @visibleForTesting
  void cut() => _http?.close(force: true);
  bool get _more => !over && plans._now.isBefore(plan.stop);
  Future<void> _wait(Duration d) async { _rest = Completer(); if (_more) await _rest.future.timeout(d, onTimeout: () {}); }

  /// The name people see in the folder.
  String _name() {
    String two(int n) => '$n'.padLeft(2, '0');
    final t = plan.start, words = [plan.title, if (plan.title != plan.channel.name) plan.channel.name].join(', ').replaceAll(RegExp(r'[\\/:*?"<>|\x00-\x1f]'), ' ').replaceAll(RegExp(r'\s+'), ' ').trim();
    return '${String.fromCharCodes(words.runes.take(70))}, ${t.year}-${two(t.month)}-${two(t.day)} ${two(t.hour)}.${two(t.minute)}';
  }

  Future<void> run() async {
    var trouble = '';
    RandomAccessFile? f;
    Timer? late;
    try {
      await plans.folder!.create(recursive: true);
      if (plan.file.isEmpty) {
        final to = '${plans.folder!.path}${Platform.pathSeparator}${_name()}';
        var n = 1;
        while (await File('$to${n > 1 ? ' $n' : ''}.ts').exists()) { n++; }
        plan.file = '$to${n > 1 ? ' $n' : ''}.ts';
      }
      f = await File(plan.file).open(mode: FileMode.append);
      plan.bytes = await f.length();
      if (plan.bytes > 0) await _goOn(f);
      plans._changed();
      late = Timer(plan.stop.difference(plans._now), () { if (!over) { _http?.close(force: true); if (!_rest.isCompleted) _rest.complete(); } });
      for (var empty = 0; _more && empty < 40;) {
        final before = plan.bytes;
        try { await _once(f); } on _Full { trouble = 'The disk is full'; break; } catch (_) { /* tried again */ } finally { _http?.close(force: true); }
        empty = plan.bytes > before ? 0 : empty + 1;
        await _wait(Duration(seconds: math.min(15, empty + 1)));
      }
      if (trouble.isEmpty && _more) trouble = plan.bytes == 0 ? 'The channel sent no picture' : 'Cut short';
    } on FileSystemException {
      trouble = 'The file could not be written';
    }
    late?.cancel();
    over = true;
    try { await f?.close(); } catch (_) {}
    final now = plans._now;
    if (plan.stop.isAfter(now)) plan.stop = now;
    plan..state = plan.bytes > 0 ? 'done' : 'failed'..note = trouble;
    if (plan.bytes == 0 && plan.file.isNotEmpty) { try { await File(plan.file).delete(); } on FileSystemException { /* it was never there */ } plan.file = ''; }
    _news.add(null);
    unawaited(_news.close());
    _end.complete();
  }

  /// After a break the clock of the file goes on where it was.
  Future<void> _goOn(RandomAccessFile f) async {
    final r = await File(plan.file).open();
    try {
      final n = math.min(plan.bytes, OneClock.packet * 1000), at = (plan.bytes ~/ OneClock.packet * OneClock.packet - n ~/ OneClock.packet * OneClock.packet);
      await r.setPosition(at);
      _clock.after(await r.read(n ~/ OneClock.packet * OneClock.packet));
    } finally { await r.close(); }
  }

  int _checked = 0;
  Future<void> _write(RandomAccessFile f, List<int> more) async {
    final b = _clock.add(more);
    if (b.isEmpty) return;
    if (plan.bytes >= _checked) {
      _checked = plan.bytes + (16 << 20);
      final n = await plans.free(plans.folder!.path);
      if (n >= 0 && n < Plans.spare) throw const _Full();
    }
    await f.writeFrom(b);
    plan.bytes += b.length;
    if (!_news.isClosed) _news.add(null);
  }

  Future<HttpClientResponse> _ask(Uri u, Map<String, String> headers) async {
    final q = await _http!.getUrl(u);
    headers.forEach(q.headers.set);
    final r = await q.close().timeout(const Duration(seconds: 20));
    if (r.statusCode >= 400) throw HttpException('${r.statusCode}');
    return r;
  }

  Future<void> _once(RandomAccessFile f) async {
    final s = await plans._source(plan.channel);
    if (!_more) return;
    _clock.join();
    _http = HttpClient()..connectionTimeout = const Duration(seconds: 12)..maxConnectionsPerHost = 1..userAgent = null..badCertificateCallback = (_, _, _) => true;
    final u = Uri.parse(s.url), r = await _ask(u, s.headers);
    var head = <int>[], list = false;
    await for (final b in r.timeout(const Duration(seconds: 20))) {
      if (!_more) return;
      if (list) { head.addAll(b); continue; }
      if (head.length < 7) {                                        // the first piece can be shorter than the word that tells a list from a film
        head.addAll(b);
        if (head.length < 7) continue;
        if (latin1.decode(head.sublist(0, 7)) == '#EXTM3U') { list = true; continue; }
        await _write(f, head);
        continue;
      }
      await _write(f, b);
    }
    if (list) await _pieces(f, r.redirects.fold(u, (a, x) => a.resolveUri(x.location)), utf8.decode(head, allowMalformed: true), s.headers);
  }

  Future<String> _text(Uri u, Map<String, String> headers) async => utf8.decode(await (await _ask(u, headers)).timeout(const Duration(seconds: 20)).expand((b) => b).toList(), allowMalformed: true);

  /// Channels sent as a list of short files: fetches each new one and joins them.
  Future<void> _pieces(RandomAccessFile f, Uri u, String text, Map<String, String> headers) async {
    var next = -1;
    while (_more) {
      final lines = const LineSplitter().convert(text);
      String? best;
      var rate = -1;
      for (var i = 0; i + 1 < lines.length; i++) {
        if (!lines[i].startsWith('#EXT-X-STREAM-INF')) continue;
        final n = int.parse(RegExp(r'[:,]BANDWIDTH=(\d+)').firstMatch(lines[i])?[1] ?? '0');
        if (n > rate) { rate = n; best = lines[i + 1].trim(); }
      }
      if (best != null) { u = u.resolve(best); text = await _text(u, headers); continue; }
      if (text.contains('#EXT-X-KEY') && !text.contains('METHOD=NONE')) throw const HttpException('protected');
      var number = 0, wait = 4.0;
      final there = <(int, String)>[];
      for (final l in lines) {
        if (l.startsWith('#EXT-X-MEDIA-SEQUENCE:')) { number = int.tryParse(l.substring(22).trim()) ?? 0; }
        else if (l.startsWith('#EXT-X-TARGETDURATION:')) { wait = math.max(1, double.tryParse(l.substring(22).trim()) ?? 4); }
        else if (l.trim().isNotEmpty && !l.startsWith('#')) { there.add((number++, l.trim())); }
      }
      if (next < 0 && there.isNotEmpty) next = there.last.$1;         // begins with the newest
      for (final (n, l) in there) {
        if (n < next || !_more) continue;
        next = n + 1;
        await for (final b in (await _ask(u.resolve(l), headers)).timeout(const Duration(seconds: 20))) { if (!_more) return; await _write(f, b); }
      }
      if (there.isNotEmpty && there.last.$1 + 1 < next) next = there.first.$1;   // the service began to count anew
      await _wait(Duration(milliseconds: (wait * 500).round()));
      if (_more) text = await _text(u, headers);
    }
  }

  /// The file from a place on, and what is added to it, for as long as it runs. Only as fast as the player takes it.
  Stream<List<int>> from(int at) async* {
    while (plan.bytes == 0 && !over) { await _soon(); }
    if (plan.bytes == 0) return;
    final f = await File(plan.file).open();
    try {
      await f.setPosition(at);
      while (true) {
        if (at < plan.bytes) { final b = await f.read(math.min(1 << 16, plan.bytes - at)); if (b.isEmpty) return; at += b.length; yield b; }
        else if (over) { return; }
        else { await _soon(); }
      }
    } finally { await f.close(); }
  }

  Future<void> _soon() => _news.isClosed ? Future.value() : _news.stream.first.timeout(const Duration(seconds: 1), onTimeout: () {}).catchError((_) {});
}

/// Each new connection starts its own clock. A file needs one that runs on, or its length is wrong and it can't be wound.
class OneClock {
  static const packet = 188, _round = 1 << 33;
  Uint8List _rest = Uint8List(0);
  int _shift = 0, _last = -1, _end = -1;
  bool _fresh = true, _plain = false, _begun = false;

  void join() { _rest = Uint8List(0); _fresh = true; _plain = false; }

  /// Goes on with a file that ends so.
  void after(Uint8List end) {
    _begun = true;
    if (end.isEmpty || end[0] != 0x47) return;
    _fresh = false;
    for (var i = 0; i + packet <= end.length; i += packet) { if (end[i] == 0x47) _clocks(end, i); }
    _fresh = true;
  }

  /// What to write for these bytes. A few of them wait for the next ones.
  Uint8List add(List<int> more) {
    final b = Uint8List(_rest.length + more.length)..setAll(0, _rest)..setAll(_rest.length, more);
    _rest = Uint8List(0);
    if (_plain) return b;
    final out = BytesBuilder(copy: false);
    var at = 0, from = 0;
    void put(int to) { if (to > from) { _begun = true; out.add(Uint8List.sublistView(b, from, to)); } from = to; }
    while (b.length - at >= packet * 2) {
      if (b[at] == 0x47 && b[at + packet] == 0x47) { _clocks(b, at); at += packet; continue; }
      put(at);
      var s = at + 1;
      while (s + packet < b.length && !(b[s] == 0x47 && b[s + packet] == 0x47)) { s++; }
      if (!_begun && s > packet * 2) { _plain = _begun = true; return b; }   // not a transport stream
      from = at = s;
    }
    put(at);
    _rest = Uint8List.sublistView(b, at);
    return out.toBytes();
  }

  static int _apart(int a, int b) { final d = (a - b) & (_round - 1); return d > _round ~/ 2 ? d - _round : d; }
  int _moved(int v) {
    if (_end >= 0 && (_fresh || _apart(v, _last).abs() > 900000)) _shift = _end + 3600 - v;
    _fresh = false;
    _last = v;
    final o = (v + _shift) & (_round - 1);
    if (_end < 0 || _apart(o, _end) > 0) _end = o;
    return o;
  }

  void _clocks(Uint8List b, int p) {
    final kind = b[p + 3] >> 4 & 3, more = kind & 2 != 0, at = p + 4 + (more ? 1 + b[p + 4] : 0);
    if (more && b[p + 4] >= 7 && b[p + 5] & 0x10 != 0) {
      final v = _moved(b[p + 6] << 25 | b[p + 7] << 17 | b[p + 8] << 9 | b[p + 9] << 1 | b[p + 10] >> 7);
      b[p + 6] = v >> 25; b[p + 7] = v >> 17; b[p + 8] = v >> 9; b[p + 9] = v >> 1; b[p + 10] = b[p + 10] & 0x7f | (v & 1) << 7;
    }
    if (b[p + 1] & 0x40 == 0 || kind & 1 == 0 || b[p + 3] & 0xc0 != 0 || at + 19 > p + packet || b[at] != 0 || b[at + 1] != 0 || b[at + 2] != 1) return;
    final id = b[at + 3];
    if (id != 0xbd && id != 0xfd && (id < 0xc0 || id > 0xef)) return;
    if (b[at + 7] & 0x80 != 0) _stamp(b, at + 9);
    if (b[at + 7] & 0x40 != 0) _stamp(b, at + 14);
  }

  void _stamp(Uint8List b, int p) {
    final v = _moved((b[p] & 0x0e) << 29 | b[p + 1] << 22 | (b[p + 2] & 0xfe) << 14 | b[p + 3] << 7 | b[p + 4] >> 1);
    b[p] = b[p] & 0xf1 | v >> 29 & 0x0e; b[p + 1] = v >> 22; b[p + 2] = v >> 14 | 1; b[p + 3] = v >> 7; b[p + 4] = v << 1 | 1;
  }
}
