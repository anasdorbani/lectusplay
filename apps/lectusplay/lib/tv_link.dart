import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart';

/// Something the TV or this app says in plain words.
class Said implements Exception {
  const Said(this.words, {this.away = false});
  final String words;
  final bool away;
}

/// What plays on the TV. Places are in seconds.
class OnTv {
  OnTv(Map<String, dynamic> o) : title = '${o['title'] ?? ''}', sub = '${o['sub'] ?? ''}', pic = '${o['pic'] ?? ''}', live = o['live'] == true, paused = o['paused'] == true, list = o['list'] == true, alike = o['alike'] == true, at = _n(o['pos']), length = _n(o['len']);
  final String title, sub, pic;
  final bool live, list, alike;
  final int length;
  bool paused;
  int at;
}

/// Where the TV wants words right now.
class TvField {
  TvField(Map<String, dynamic> o) : id = '${o['id']}', label = '${o['label'] ?? ''}', text = '${o['text'] ?? ''}', secret = o['secret'] == true, wanted = o['now'] == true;
  final String id, label, text;
  final bool secret, wanted;
}

int _n(Object? v) => v is num ? v.toInt() : 0;

/// Talks to the LectusPlay app on a TV in the same home network: the page its "Phone remote" serves, on port 8090.
class TvLink extends ChangeNotifier {
  /// One for the whole app, in memory only: address and pass are forgotten when the app closes. For a watch the phone's own safe keeps them (lib/watch.dart), until [forget].
  static TvLink one = TvLink();

  String host = '', page = '', said = '';
  int port = 8090, sleep = 0;
  bool away = false;
  OnTv? now;
  TvField? field;
  Uint8List? picture;
  String _pass = '', _pic = '';
  bool get connected => _pass.isNotEmpty;

  /// For the phone's own safe only.
  String get pass => _pass;

  late final _client = HttpClient()
    ..connectionTimeout = const Duration(seconds: 5)
    ..findProxy = ((_) => 'DIRECT')
    ..userAgent = Platform.isIOS ? 'LectusPlay iPhone' : Platform.isAndroid ? 'LectusPlay Android' : 'LectusPlay';

  /// Accepts "192.168.1.20", "192.168.1.20:8090" and the whole link behind the TV's QR code. Only addresses of a home network.
  static (String, int)? parse(String text) {
    final m = RegExp(r'^(?:http://)?(\d{1,3}(?:\.\d{1,3}){3})(?::(\d{1,5}))?(?:/.*)?$').firstMatch(text.trim());
    if (m == null) return null;
    final ip = InternetAddress.tryParse(m[1]!), port = int.parse(m[2] ?? '8090');
    if (ip == null || port < 1 || port > 65535) return null;
    final [a, b, _, _] = ip.rawAddress;
    return a == 10 || a == 127 || a == 192 && b == 168 || a == 172 && b >= 16 && b < 32 ? (m[1]!, port) : null;
  }

  Future<Uint8List> ask(String path, Map<String, Object> what) async {
    final int status;
    final Uint8List bytes;
    try {
      (status, bytes) = await _post(path, what).timeout(const Duration(seconds: 12));
    } on Exception {
      throw const Said('The TV does not answer. Is LectusPlay open there?', away: true);
    }
    if (status == 200) return bytes;
    if (status == 403 && path != '/unlock') forget();
    throw Said(utf8.decode(bytes, allowMalformed: true));
  }

  Future<(int, Uint8List)> _post(String path, Map<String, Object> what) async {
    final body = utf8.encode(jsonEncode(what)), r = await _client.postUrl(Uri(scheme: 'http', host: host, port: port, path: path));
    r.headers.contentType = ContentType.json;
    if (_pass.isNotEmpty) r.headers.set('x-pass', _pass);
    r..followRedirects = false..contentLength = body.length..add(body);
    final a = await r.close(), b = BytesBuilder(copy: false);
    await a.forEach(b.add);
    return (a.statusCode, b.takeBytes());
  }

  Future<void> connect(String address, String code) async {
    final to = parse(address);
    if (to == null) throw const Said('Type the numbers of the address, such as 192.168.1.20');
    host = to.$1; port = to.$2;
    _pass = '';
    final o = jsonDecode(utf8.decode(await ask('/unlock', {'code': code.trim()}))) as Map<String, dynamic>;
    _pass = '${o['pass'] ?? ''}';
    if (!connected) throw const Said('That did not work. Try again.');
    await look();
    notifyListeners();
  }

  void forget() {
    _pass = _pic = page = '';
    now = null; field = null; picture = null; away = false; sleep = 0;
    notifyListeners();
  }

  /// Asks what is on the TV.
  Future<void> look() async {
    if (!connected) return;
    final before = _sent;
    try {
      final s = jsonDecode(utf8.decode(await ask('/state', const {}))) as Map<String, dynamic>;
      away = false;
      if (!connected || before != _sent) return; // something was pressed meanwhile, so this is old
      Map<String, dynamic>? part(String k) => s[k] is Map<String, dynamic> ? s[k] as Map<String, dynamic> : null;
      now = switch (part('now')) { final o? => OnTv(o), _ => null };
      field = switch (part('field')) { final o? => TvField(o), _ => null };
      page = '${s['page'] ?? ''}'; sleep = _n(s['sleep']);
      final id = now?.pic ?? '';
      if (id != _pic) { _pic = id; picture = null; if (id.isNotEmpty) unawaited(_paint(id)); }
    } on Said catch (e) {
      e.away ? away = true : _say(e.words);
    } on FormatException {
      away = true;
    }
    notifyListeners();
  }

  Future<void> _paint(String id) async {
    try {
      final b = await ask('/pic', {'id': id});
      if (id == _pic) { picture = b; notifyListeners(); }
    } on Said { /* the title is enough */ }
  }

  // One thing after the other, so that nothing arrives out of order.
  Future<void> _line = Future.value();
  int _waiting = 0, _sent = 0;

  Future<void> send(Map<String, Object> what) {
    _waiting++; _sent++;
    return _line = _line.then((_) => ask('/do', what)).then((b) { away = false; _say(utf8.decode(b, allowMalformed: true)); }, onError: (Object e) => _say(e is Said ? e.words : 'That did not work. Try again.')).whenComplete(() => _waiting--);
  }

  void _say(String words) { said = words; if (words.isNotEmpty) notifyListeners(); }
  void heard() => said = '';

  /// Presses a key. [again] counts the repeats of a held key; those are dropped while the TV is slow, so it never runs on.
  void key(String name, {int again = 0, bool long = false}) {
    if (again > 0 && _waiting > 1) return;
    send({'what': 'key', 'key': name, if (again > 0) 'again': again, if (long) 'hold': 1});
  }

  void home() => send({'what': 'go', 'to': 'home'});
  void pause() { if (now case final n?) { n.paused = !n.paused; notifyListeners(); } key('playpause'); }
  void stop() => send({'what': 'stop'});
  void list() => send({'what': now?.list ?? false ? 'list' : 'alike'});
  void sleepIn(int minutes) { sleep = minutes; notifyListeners(); send({'what': 'sleep', 'minutes': minutes}); }

  void skip(int seconds) {
    final n = now;
    if (n == null || n.live || n.length == 0) return key(seconds < 0 ? 'rew' : 'fwd');
    n.at = (n.at + seconds).clamp(0, n.length);
    notifyListeners();
    send({'what': 'seek', 'to': n.at});
  }

  /// Types on the TV. Only the newest text counts while an older one is on its way.
  void type(String text, {bool done = false}) {
    final id = field?.id;
    if (id == null) return;
    final idle = _text == null;
    _text = (id, text, done);
    if (!idle) return;
    _waiting++; _sent++;
    _line = _line.then((_) {
      final (i, t, d) = _text!;
      _text = null;
      return ask('/do', {'what': 'text', 'id': i, 'text': t, if (d) 'done': 1});
    }).then((b) => _say(utf8.decode(b, allowMalformed: true)), onError: (Object e) { _text = null; _say(e is Said ? e.words : 'That did not work. Try again.'); }).whenComplete(() => _waiting--);
  }
  (String, String, bool)? _text;
}

/// A TV for the tests and pictures: remembers what it was asked and answers with [state].
class FakeTv extends TvLink {
  FakeTv({this.state = const {}, this.art, this.code = '1234'});
  Map<String, Object?> state;
  Uint8List? art;
  final String code;
  final asked = <(String, Map<String, Object>)>[];
  List<Map<String, Object>> get done => [for (final (p, o) in asked) if (p == '/do') o];
  @override
  Future<Uint8List> ask(String path, Map<String, Object> what) async {
    asked.add((path, what));
    if (path == '/unlock' && what['code'] != code) throw const Said('That is not the code on the TV.');
    return switch (path) { '/unlock' => utf8.encode('{"pass":"p"}'), '/state' => utf8.encode(jsonEncode(state)), '/pic' => art ?? Uint8List(0), _ => Uint8List(0) };
  }
}
