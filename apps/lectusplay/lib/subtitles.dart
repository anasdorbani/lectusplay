import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'data.dart';

/// How a browser gets a file; null everywhere else (lib/main_web.dart).
Future<List<int>> Function(String url, {Map<String, String> headers, Object? body})? fetched;

/// What is said, and when, in ms.
class Said {
  const Said(this.from, this.to, this.text, {this.above = false});
  final int from, to;
  final String text;

  /// Signs and songs often stand at the top.
  final bool above;
}

/// The lines of a subtitle file, whatever kind it is: SRT, WebVTT, ASS or MicroDVD.
class Lines {
  Lines(this.name, List<Said> all) : all = [...all]..sort((a, b) => a.from - b.from);
  final String name;
  final List<Said> all;

  /// What is said at a moment. Two people can speak at once.
  List<Said> at(int ms) {
    var a = 0, b = all.length;
    while (a < b) { final m = (a + b) >> 1; all[m].from <= ms ? a = m + 1 : b = m; }
    return [for (final s in all.sublist(a < 12 ? 0 : a - 12, a)) if (ms < s.to) s];
  }

  /// [language] says which older alphabet the file may be in; [fps] is that of the film, for files that count frames.
  static Lines read(String name, List<int> bytes, {String language = '', double fps = 0}) {
    final s = words(bytes, language).replaceAll('\r\n', '\n').replaceAll('\r', '\n').replaceFirst('\uFEFF', '');
    final l = s.contains(RegExp(r'^Dialogue:', multiLine: true)) ? _ass(s) : s.contains('-->') ? _srt(s) : _frames(s, fps > 0 ? fps : 23.976);
    if (l.isEmpty) throw const FormatException('no subtitles in it');
    return Lines(name, l);
  }

  static final _time = RegExp(r'(?:(\d+):)?(\d{1,2}):(\d{1,2})[.,](\d{1,3})\s*-->\s*(?:(\d+):)?(\d{1,2}):(\d{1,2})[.,](\d{1,3})(.*)');
  static int _ms(String? h, String m, String s, String part) => ((int.parse(h ?? '0') * 60 + int.parse(m)) * 60 + int.parse(s)) * 1000 + int.parse(part.padRight(3, '0'));
  static String _clean(String s) => s.replaceAll(RegExp(r'<[^<>\n]{1,60}>|\{\\[^}]*\}'), '').replaceAllMapped(RegExp('&(amp|lt|gt|nbsp|lrm|rlm|quot|#39);'), (m) => switch (m[1]) { 'amp' => '&', 'lt' => '<', 'gt' => '>', 'nbsp' => ' ', 'quot' => '"', '#39' => '’', _ => '' }).split('\n').map((l) => l.trim()).where((l) => l.isNotEmpty).join('\n');
  static List<Said> _srt(String s) {
    final m = _time.allMatches(s).toList(), out = <Said>[];
    for (final (i, x) in m.indexed) {
      var text = s.substring(x.end, i + 1 < m.length ? m[i + 1].start : s.length);
      // Before the next time stands its number or name, after an empty line.
      if (text.indexOf(RegExp(r'\n[ \t]*\n')) case final end when end >= 0) text = text.substring(0, end);
      final t = _clean(text), low = RegExp(r'\bline:(-?\d+)%').firstMatch(x[9]!);
      if (t.isNotEmpty) out.add(Said(_ms(x[1], x[2]!, x[3]!, x[4]!), _ms(x[5], x[6]!, x[7]!, x[8]!), t, above: text.contains(RegExp(r'\{\\an[789]\}')) || low != null && int.parse(low[1]!) < 40));
    }
    return out;
  }

  static List<Said> _ass(String s) {
    final order = RegExp(r'^\[Events\][^\[]*?^Format:(.*)$', multiLine: true, dotAll: false).firstMatch(s)?[1]?.split(',').map((x) => x.trim()).toList();
    final f = order != null && order.contains('Text') ? order : const ['Layer', 'Start', 'End', 'Style', 'Name', 'MarginL', 'MarginR', 'MarginV', 'Effect', 'Text'], a = f.indexOf('Start'), b = f.indexOf('End');
    int? time(String t) { final m = RegExp(r'^(\d+):(\d+):(\d+)[.:](\d+)$').firstMatch(t.trim()); return m == null ? null : _ms(m[1], m[2]!, m[3]!, m[4]!); }
    final out = <Said>[];
    for (final m in RegExp(r'^Dialogue:(.*)$', multiLine: true).allMatches(s)) {
      final p = m[1]!.split(',');
      if (p.length < f.length) continue;
      final from = time(p[a]), to = time(p[b]), raw = p.sublist(f.length - 1).join(',');
      if (from == null || to == null || raw.contains(RegExp(r'\\p[1-9]'))) continue;                       // a drawing, no words
      final t = _clean(raw.replaceAll(RegExp(r'\\[Nn]'), '\n').replaceAll(r'\h', ' '));
      if (t.isNotEmpty) out.add(Said(from, to, t, above: raw.contains(RegExp(r'\\an[789]'))));
    }
    return out;
  }

  static List<Said> _frames(String s, double fps) => [
    for (final m in RegExp(r'^\{(\d+)\}\{(\d+)\}(.+)$', multiLine: true).allMatches(s))
      if (_clean(m[3]!.replaceAll('|', '\n').replaceAll(RegExp(r'\{[a-zA-Z]:[^}]*\}'), '')) case final t when t.isNotEmpty && m[2] != '1') Said((int.parse(m[1]!) * 1000 / fps).round(), (int.parse(m[2]!) * 1000 / fps).round(), t),
  ];

  /// Older files use the alphabet of their language.
  static String words(List<int> b, String language) {
    if (b.length > 1 && (b[0] == 0xff && b[1] == 0xfe || b[0] == 0xfe && b[1] == 0xff)) {
      final low = b[0] == 0xff;
      return String.fromCharCodes([for (var i = 2; i + 1 < b.length; i += 2) low ? b[i] | b[i + 1] << 8 : b[i] << 8 | b[i + 1]]);
    }
    try { return utf8.decode(b); } on FormatException { /* an older alphabet */ }
    // Arabic letters written in the old way are nearly all of the upper half, with few plain letters between them.
    final high = b.where((x) => x > 127).length, plain = b.where((x) => x > 64 && x < 91 || x > 96 && x < 123).length;
    final page = language == 'ar' || language.isEmpty && high > plain ? _arabic : language == 'tr' ? _turkish : _west;
    return String.fromCharCodes([for (final x in b) x < 128 ? x : page.codeUnitAt(x - 128)]);
  }

  static const _c = '€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008dŽ\u008f\u0090‘’“”•–—˜™š›œ\u009džŸ';
  static final _west = _c + String.fromCharCodes([for (var i = 160; i < 256; i++) i]);
  static final _turkish = _west.replaceAll('Ð', 'Ğ').replaceAll('Ý', 'İ').replaceAll('Þ', 'Ş').replaceAll('ð', 'ğ').replaceAll('ý', 'ı').replaceAll('þ', 'ş');
  static const _arabic = '€پ‚ƒ„…†‡ˆ‰ٹ‹Œچژڈگ‘’“”•–—ک™ڑ›œ\u200c\u200dں\u00a0،¢£¤¥¦§¨©ھ«¬\u00ad®¯°±²³´µ¶·¸¹؛»¼½¾؟ہءآأؤإئابةتثجحخدذرزسشصض×طظعغـفقكàلâمنهوçèéêëىيîïًٌٍَôُِ÷ّùْûü\u200e\u200fے';
}

/// One file of subtitles that can be fetched.
class Offer {
  const Offer(this.name, {this.url = '', this.file = 0, this.deaf = false, this.downloads = 0, this.fps = 0, this.from = '', this.language = '', this.season = 0, this.number = 0});
  final String name, url, from, language;

  /// Its number at OpenSubtitles, when there is no [url] yet.
  final int file, downloads, season, number;

  /// A thousand times the frames a second it was made for, or 0.
  final int fps;

  /// For people who don't hear: it also says what sounds there are.
  final bool deaf;
}

/// What a subtitle is looked for.
typedef Sought = ({String name, int year, int season, int number});

/// Subtitles from the internet. Works without a key; with the person's own OpenSubtitles or SubDL key it finds more. The same places as Online.java of the TV app.
class Online {
  Online(this.lib);
  final Library lib;

  /// Where to ask; the tests say otherwise.
  static final at = {'meta': 'https://v3-cinemeta.strem.io', 'subs': 'https://opensubtitles-v3.strem.io', 'os': 'https://api.opensubtitles.com/api/v1', 'subdl': 'https://api.subdl.com/api/v1', 'subdlfiles': 'https://dl.subdl.com'};
  static const languages = {'en': 'English', 'fr': 'French', 'ar': 'Arabic', 'es': 'Spanish', 'de': 'German', 'it': 'Italian', 'pt-pt': 'Portuguese', 'tr': 'Turkish', 'nl': 'Dutch', 'pl': 'Polish'};
  static const _three = {'en': ['eng'], 'fr': ['fra', 'fre'], 'ar': ['ara'], 'es': ['spa', 'spn'], 'de': ['deu', 'ger'], 'it': ['ita'], 'pt-pt': ['por', 'pob'], 'tr': ['tur'], 'nl': ['nld', 'dut'], 'pl': ['pol']};
  static final _known = <String, String>{};
  static String? _token;

  String get _os => lib.choice('os.key', '');
  String get _subdl => lib.choice('subdl.key', '');

  static Future<List<int>> _bytes(String url, {Map<String, String> headers = const {}, Object? body, int most = 8 << 20}) async {
    if (fetched case final f?) return f(url, headers: headers, body: body);
    final c = HttpClient()..connectionTimeout = const Duration(seconds: 12)..userAgent = 'LectusPlay';
    try {
      final q = body == null ? await c.getUrl(Uri.parse(url)) : await c.postUrl(Uri.parse(url));
      headers.forEach(q.headers.set);
      if (body != null) { q.headers.contentType = ContentType.json; q.add(utf8.encode(jsonEncode(body))); }
      final r = await q.close().timeout(const Duration(seconds: 20));
      if (r.statusCode != 200) throw Refused(r.statusCode);
      final out = BytesBuilder();
      await for (final b in r.timeout(const Duration(seconds: 20))) { out.add(b); if (out.length > most) throw const HttpException('too much'); }
      return out.takeBytes();
    } finally { c.close(force: true); }
  }

  static Future<Map<String, dynamic>> _json(String url, {Map<String, String> headers = const {}, Object? body}) async => jsonDecode(utf8.decode(await _bytes(url, headers: headers, body: body), allowMalformed: true)) as Map<String, dynamic>;
  static List<Map<String, dynamic>> _list(Object? v) => [if (v is List) for (final x in v) if (x is Map<String, dynamic>) x];
  static String _text(Object? v) => v == null ? '' : '$v';
  static int _int(Object? v) => int.tryParse(_text(v)) ?? 0;

  /// With a key of the person's own, that one is asked first. [fps] is that of the film, or 0. The best match comes first.
  Future<List<Offer>> find(Sought s, String language, double fps) async {
    if (_os.isNotEmpty) { try { final l = await _own(s, language); if (l.isNotEmpty) return l; } catch (_) { /* then the open one */ } }
    Object? bad;
    final l = <Offer>[];
    try { l.addAll(await _free(s, language, (fps * 1000).round())); } catch (e) { bad = e; }
    if (_subdl.isNotEmpty) { try { l.addAll(await _more(s, language)); bad = null; } catch (e) { bad ??= e; } }
    if (l.isEmpty && bad != null) throw bad;
    return l;
  }

  static String same(String s) => s.toLowerCase().replaceAll(RegExp(r'[^\p{L}\p{N}]+', unicode: true), '');

  /// The number of a title at IMDb by its name and year; empty when nobody knows it.
  static Future<String> imdb(Sought s) async {
    final show = s.number > 0, key = '$show/${same(s.name)}/${s.year}';
    if (_known[key] case final id?) return id;
    var id = '', second = '';
    for (final o in _list((await _json('${at['meta']}/catalog/${show ? 'series' : 'movie'}/top/search=${Uri.encodeComponent(s.name)}.json'))['metas'])) {
      final t = _text(o['id']);
      if (!RegExp(r'^tt\d{5,10}$').hasMatch(t) || same(_text(o['name'])) != same(s.name)) continue;
      final year = _int(RegExp(r'^\d{4}').firstMatch(_text(o['releaseInfo']))?[0]);
      if (s.year == 0 || year == 0 || (year - s.year).abs() < 2) { id = t; break; }
      if (show && second.isEmpty) second = t;                       // services often give the year of the last season
    }
    if (id.isEmpty) id = second;
    if (id.isNotEmpty) _known[key] = id;
    return id;
  }

  /// Lines made for another speed of the picture drift away from the voices.
  static int _rank(Offer o, int fps) => (fps > 0 && o.fps > 0 && (o.fps - fps).abs() > 100 ? 2 : 0) + (o.deaf ? 1 : 0);
  static List<Offer> _best(List<Offer> l, int fps, int most) => [for (var r = 0; r < 4; r++) ...l.where((o) => _rank(o, fps) == r)].take(most).toList();

  Future<List<Offer>> _free(Sought s, String language, int fps) async {
    final id = await imdb(s), codes = _three[language] ?? [language];
    if (id.isEmpty) return const [];
    final a = await _json('${at['subs']}/subtitles/${s.number > 0 ? 'series/$id:${s.season}:${s.number}' : 'movie/$id'}.json');
    return _best([
      for (final o in _list(a['subtitles'])) if (codes.contains(o['lang']) && _text(o['url']).startsWith('http')) () {
        final name = _text(o['subtitleFileName']).replaceFirst(RegExp(r'\.(srt|sub|ass|ssa|vtt)$', caseSensitive: false), '');
        return Offer(name, url: _text(o['url']), fps: _int(o['fpsMilli']), language: language, deaf: RegExp(r'\b(?:HI|SDH|CC)\b|hearing', caseSensitive: false).hasMatch(name));
      }(),
    ], fps, 15);
  }

  Future<List<Offer>> _own(Sought s, String language) async {
    // The service wants its questions in alphabetical order and lower case.
    final q = [if (s.number > 0) 'episode_number=${s.number}', 'languages=$language', 'order_by=download_count', 'query=${Uri.encodeQueryComponent(s.name.toLowerCase())}', if (s.number > 0) 'season_number=${s.season}' else if (s.year > 0) 'year=${s.year}'].join('&');
    return [
      for (final d in _list((await _json('${at['os']}/subtitles?$q', headers: {'Api-Key': _os, 'Accept': 'application/json'}))['data'])) if (d['attributes'] case final Map<String, dynamic> o) if (_list(o['files']).firstOrNull case final f?)
        Offer(_text(o['release']), file: _int(f['file_id']), downloads: _int(o['download_count']), deaf: o['hearing_impaired'] == true, from: 'OpenSubtitles', language: language),
    ].take(12).toList();
  }

  /// SubDL answers only with a key of the person's own. Its files come zipped, sometimes a whole season in one.
  Future<List<Offer>> _more(Sought s, String language) async {
    final id = await imdb(s).catchError((_) => ''), show = s.number > 0;
    final q = [if (id.isEmpty) 'film_name=${Uri.encodeQueryComponent(s.name)}' else 'imdb_id=$id', if (id.isEmpty && !show && s.year > 0) 'year=${s.year}', show ? 'type=tv&season_number=${s.season}&episode_number=${s.number}' : 'type=movie', 'languages=${language.substring(0, 2).toUpperCase()}', 'subs_per_page=30', 'api_key=${Uri.encodeQueryComponent(_subdl)}'].join('&');
    return _best([
      for (final o in _list((await _json('${at['subdl']}/subtitles?$q'))['subtitles'])) if (_text(o['url']) case final u when u.isNotEmpty && (!show || _int(o['episode']) == 0 || _int(o['episode']) == s.number))
        Offer(_text(o['release_name']), url: u.startsWith('http') ? u : '${at['subdlfiles']}${u.startsWith('/') ? '' : '/'}$u', deaf: o['hi'] == true, from: 'SubDL', language: language, season: s.season, number: s.number),
    ], 0, 10);
  }

  Future<Lines> fetch(Offer o, {double fps = 0}) async {
    var url = o.url;
    if (url.isEmpty) url = await _link(o.file);
    var b = await _bytes(url, most: 4 << 20);
    if (b.length > 3 && b[0] == 0x50 && b[1] == 0x4b) b = unzip(Uint8List.fromList(b), o.season, o.number);
    return Lines.read('${languages[o.language] ?? 'Subtitles'}, found online', b, language: o.language, fps: fps);
  }

  Future<String> _link(int file) async {
    final user = lib.choice('os.user', ''), password = lib.choice('os.pass', ''), had = _token != null;
    if (!had && user.isNotEmpty && password.isNotEmpty) _token = _text((await _json('${at['os']}/login', headers: {'Api-Key': _os}, body: {'username': user, 'password': password}))['token']);
    try {
      final link = _text((await _json('${at['os']}/download', headers: {'Api-Key': _os, if (_token != null) 'Authorization': 'Bearer $_token'}, body: {'file_id': file, 'sub_format': 'srt'}))['link']);
      return link.startsWith('http') ? link : throw const HttpException('no file');
    } on Refused catch (e) {
      if (e.code != 401 || !had) rethrow;
      _token = null;                                                // it lasts a day: sign in again
      return _link(file);
    }
  }

  /// The lines for this episode, or the only ones there are.
  static List<int> unzip(Uint8List z, int season, int number) {
    final d = ByteData.sublistView(z), all = <(String, List<int> Function())>[];
    var end = z.length - 22;
    while (end >= 0 && d.getUint32(end, Endian.little) != 0x06054b50) { end--; }
    if (end < 0) throw const FormatException('not a zip');
    var p = d.getUint32(end + 16, Endian.little);
    for (var i = d.getUint16(end + 10, Endian.little); i > 0 && d.getUint32(p, Endian.little) == 0x02014b50; i--) {
      final how = d.getUint16(p + 10, Endian.little), packed = d.getUint32(p + 20, Endian.little), size = d.getUint32(p + 24, Endian.little), n = d.getUint16(p + 28, Endian.little), at = d.getUint32(p + 42, Endian.little);
      final name = latin1.decode(z.sublist(p + 46, p + 46 + n));
      if (RegExp(r'\.(srt|vtt|ass|ssa|sub)$', caseSensitive: false).hasMatch(name) && size < 4 << 20) {
        all.add((name, () {
          final from = at + 30 + d.getUint16(at + 26, Endian.little) + d.getUint16(at + 28, Endian.little), b = z.sublist(from, from + packed);
          return how == 0 ? b : ZLibDecoder(raw: true).convert(b);
        }));
      }
      p += 46 + n + d.getUint16(p + 30, Endian.little) + d.getUint16(p + 32, Endian.little);
    }
    final mine = RegExp('(?:s0*$season[ ._-]*e(?:p)?0*$number|\\b0*${season}x0*$number)(?!\\d)', caseSensitive: false), hit = number > 0 ? all.where((f) => mine.hasMatch(f.$1)).firstOrNull : null;
    // A pack without this episode: the lines of another one would be wrong.
    if (hit == null && (all.isEmpty || number > 0 && all.length > 1)) throw const FormatException('not in the file');
    return (hit ?? all.first).$2();
  }
}

class Refused implements Exception {
  const Refused(this.code);
  final int code;
}
