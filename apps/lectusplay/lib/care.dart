import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart' show kIsWeb;

import 'data.dart';
import 'home_sync.dart';

/// Looking after LectusPlay Home: what the pages in lib/screens/care_*.dart ask of it (docs/home.md, "Looking after it", "Guests" and "Away from home").

typedef Answer = Map<String, dynamic>;
List<Answer> _list(Object? v) => v is List ? [for (final x in v) if (x is Map) x.cast<String, dynamic>()] : const [];
List<String> _words(Object? v) => v is List ? [for (final x in v) '$x'] : const [];
String _s(Object? v) => v is String ? v : '';
int _n(Object? v) => v is num ? v.toInt() : 0;
DateTime? _t(Object? v) => _n(v) > 0 ? DateTime.fromMillisecondsSinceEpoch(_n(v)) : null;
String _in(String s) => Uri.encodeComponent(s);

/// Whether these pages are for whoever watches now: the admin of a device that has joined.
bool mayCare(Library lib, Homes home) => home.joined && home.admin && lib.me.admin;

/// Somebody who watches now. [who] is a number of a person; [person] is said for a guest, too.
class Plays {
  Plays(Answer m) : who = _s(m['who']), person = _s(m['person']), device = _s(m['device']), name = _s(m['name']), sub = _s(m['sub']), way = _s(m['way']), live = m['live'] == true, paused = m['paused'] == true, at = _n(m['at']), length = _n(m['length']);
  final String who, person, device, name, sub, way;
  final bool live, paused;
  final int at, length;
  double get part => live || length <= 0 ? 0 : (at / length).clamp(0, 1).toDouble();
}

class Seen {
  Seen(Answer m) : name = _s(m['name']), sub = _s(m['sub']), minutes = _n(m['minutes']);
  final String name, sub;
  final int minutes;
}

/// What one person watched on one day.
class DayOf {
  DayOf(Answer m) : who = _s(m['who']), person = _s(m['person']), minutes = _n(m['minutes']), titles = [for (final t in _list(m['titles'])) Seen(t)];
  final String who, person;
  final int minutes;
  final List<Seen> titles;
}

class Watching {
  Watching(Answer m) : now = [for (final x in _list(m['now'])) Plays(x)], days = {for (final d in _list(m['days'])) if (DateTime.tryParse(_s(d['day'])) case final t?) DateTime(t.year, t.month, t.day): [for (final p in _list(d['people'])) DayOf(p)]}, off = _words(m['off']).toSet();
  final List<Plays> now;
  final Map<DateTime, List<DayOf>> days;

  /// Of these nothing is kept.
  final Set<String> off;
  int minutes(DateTime day) => (days[day] ?? const []).fold(0, (a, p) => a + p.minutes);
}

/// A copy of everything Home cannot get again.
class Copy {
  Copy(Answer m) : id = _s(m['id']), why = _s(m['why']), version = _s(m['version']), made = _t(m['made']), bytes = _n(m['bytes']), good = m['broken'] != true && m['newer'] != true, newer = m['newer'] == true;
  final String id, why, version;
  final DateTime? made;
  final int bytes;
  final bool good, newer;
}

class Copies {
  Copies(Answer m) : all = [for (final c in _list(m['copies'])) Copy(c)], weekly = m['weekly'] == true, there = m['there'] != false, folder = _s(m['folder']), at = _s(m['at']), words = _s(m['words']), problem = _s(m['problem']), back = switch (m['put_back']) { {'at': final num t, 'ok': final bool ok} => (DateTime.fromMillisecondsSinceEpoch(t.toInt()), ok), _ => null };
  final List<Copy> all;
  final bool weekly, there;

  /// What was chosen, '' for the usual place, and where that is.
  final String folder, at;
  final String words, problem;

  /// How it went when one was put back the last time, and when.
  final (DateTime, bool)? back;
  DateTime? get last => [for (final c in all) if (c.good) ?c.made].firstOrNull;
}

class Happened {
  Happened(Answer m) : at = _t(m['t']) ?? DateTime(0), kind = _s(m['kind']), what = _s(m['what']), words = _s(m['words']), todo = _s(m['todo']), bad = m['bad'] == true, about = _s((m['with'] as Map?)?['folder']);
  final DateTime at;

  /// [about] is the folder it is about, if any.
  final String kind, what, words, todo, about;
  final bool bad;
}

class DiskOf {
  DiskOf(Answer m) : place = _s(m['place']), state = _s(m['state']), free = _n(m['free']), all = _n(m['all']);
  final String place, state;
  final int free, all;
  bool get good => state != 'low' && state != 'full';
}

/// A program that hears what happens.
class Hook {
  Hook(Answer m) : id = _s(m['id']), name = _s(m['name']), form = _s(m['form']), to = _s(m['to']), events = _words(m['events']).toSet(), on = m['on'] != false, last = _t((m['last'] as Map?)?['at']), good = (m['last'] as Map?)?['ok'] != false, words = _s((m['last'] as Map?)?['words']);
  final String id, name, form, to, words;
  final Set<String> events;
  final bool on, good;
  final DateTime? last;
}

/// A small program beside Home (docs/plugins.md). [can] is what it asks for, [may] what it was given.
class PluginOf {
  PluginOf(Answer m) : id = _s(m['id']), name = _s(m['name']), version = _s(m['version']), about = _s(m['about']), to = _s(m['to']), can = _words(m['can']), may = _words(m['may']).toSet(), on = m['on'] == true, paused = m['paused'] == true, good = (m['last'] as Map?)?['ok'] != false, words = _s((m['last'] as Map?)?['words']);
  final String id, name, version, about, to, words;
  final List<String> can;
  final Set<String> may;
  final bool on, paused, good;
}

class KeyOf {
  KeyOf(Answer m) : id = _s(m['id']), name = _s(m['name']), rights = _words(m['rights']).toSet(), made = _t(m['made']), used = _t(m['used']);
  final String id, name;
  final Set<String> rights;
  final DateTime? made, used;
}

/// A link to one title for somebody without an account.
class GuestLink {
  GuestLink(Answer m) : id = _s(m['id']), item = _s(m['item']), name = _s(m['name']), by = _s(m['by']), until = _t(m['until']) ?? DateTime(0), most = _n(m['most']), opened = _t(m['opened']), seen = _n(m['seen']), now = _n(m['now']);
  final String id, item, name, by;
  final DateTime until;
  final DateTime? opened;
  final int most, seen, now;
}

class AwayDevice {
  AwayDevice(Answer m) : name = _s(m['name']), kind = _s(m['kind']), way = _s(m['way']), used = _t(m['used']);
  final String name, kind, way;
  final DateTime? used;
}

class Away {
  Away(Answer m) : state = _s(m['state']), next = _s(m['next']), stands = _s((m['tailscale'] as Map?)?['stands']), own = _s((m['own'] as Map?)?['address']), on = (m['own'] as Map?)?['on'] == true, proxies = _words((m['own'] as Map?)?['proxies']),
    refused = _s(((m['own'] as Map?)?['refused'] as Map?)?['from']), why = _s(((m['own'] as Map?)?['refused'] as Map?)?['why']), addresses = [for (final a in _list(m['addresses'])) (_s(a['at']), _s(a['kind']))], devices = [for (final d in _list(m['devices'])) AwayDevice(d)];

  /// "nothing", "here", "home", "ready" or "own"; and the one step that is next, '' for none.
  final String state, next;

  /// Tailscale on the computer of Home: "none", "off", "login" or "on".
  final String stands;

  /// The address of one's own, and the last proxy that was sent away, with the reason.
  final String own, refused, why;
  final bool on;
  final List<String> proxies;
  final List<(String, String)> addresses;
  final List<AwayDevice> devices;
}

/// The calls. What goes wrong is a [NoHome] with words that can be shown.
class Care {
  const Care(this.home);
  final Homes home;

  Future<Answer> _get(String path) async => _of(await home.request('GET', path));
  Future<Answer> _do(String method, String path, [Object? body]) async => _of(await home.request(method, path, body ?? const <String, Object>{}));
  static Answer _of(Object? v) => v is Map ? v.cast<String, dynamic>() : <String, dynamic>{};

  Future<String> version() async => _s((await _get('/v1/care'))['version']);

  Future<Watching> watched({int days = 14}) async => Watching(await _get('/v1/care/watched?days=$days'));
  Future<void> leaveOut(Set<String> who) => _do('PUT', '/v1/care/watched', {'off': [...who]});
  Future<void> forgetWatched([String who = '']) => _do('DELETE', '/v1/care/watched${who.isEmpty ? '' : '?who=${_in(who)}'}');

  Future<(List<Happened>, bool)> log({String kind = '', DateTime? before, int count = 60}) async {
    final m = await _get('/v1/care/log?${[if (kind.isNotEmpty) 'kind=$kind', if (before != null) 'before=${before.millisecondsSinceEpoch}', 'count=$count'].join('&')}');
    return ([for (final e in _list(m['entries'])) Happened(e)], m['more'] == true);
  }
  Future<(String, String)> help() async { final m = await _get('/v1/care/help'); return (_s(m['name']), _s(m['text'])); }
  Future<List<DiskOf>> disks() async => [for (final d in _list((await _get('/v1/care/disks'))['disks'])) DiskOf(d)];

  // ---- backup

  Future<Copies> copies() async => Copies(await _get('/v1/care/copies'));
  Future<Copies> copy() async => Copies(await _do('POST', '/v1/care/copies'));
  Future<Copies> setCopies({bool? weekly, String? folder}) async => Copies(await _do('PUT', '/v1/care/copies', {'weekly': ?weekly, 'folder': ?folder}));
  Future<Copies> throwAway(Copy c) async => Copies(await _do('DELETE', '/v1/care/copies/${_in(c.id)}'));
  Future<void> putBack(Copy c) => _do('POST', '/v1/care/copies/${_in(c.id)}/back');

  /// Home locks it with [password] and gives it once. False when nobody chose a place for it.
  Future<bool> take(Copy c, String password) async {
    final m = await _do('POST', '/v1/care/copies/${_in(c.id)}/file', {'password': password});
    return CareFiles.save('${await home.base()}${_s(m['at'])}', _s(m['name']));
  }

  /// Brings a copy from a file: where it is now. [bringEnd] opens it with its password.
  Future<String> bring(CareFile f, void Function(double part) tell) async {
    final at = _s((await _do('POST', '/v1/care/bring', {'bytes': f.bytes}))['at']), base = await home.base();
    var sent = 0, tries = 0;
    while (sent < f.bytes) {
      try {
        final (code, m) = await CareFiles.put('$base$at?from=$sent', await f.read(sent, sent + _piece > f.bytes ? f.bytes : sent + _piece));
        // Whoever lost an answer hears where it goes on.
        if (code != 200 && code != 409) throw Homes.refusal(m);
        if (m is! Map || m['got'] is! num) throw Homes.refusal(null);
        if (_n(m['got']) <= sent && ++tries > 3) throw Homes.refusal(null);
        sent = _n(m['got']);
      } on NoHome { rethrow; } catch (_) {
        if (++tries > 3) throw const NoHome(code: 'away', words: 'LectusPlay Home does not answer.');
        await Future<void>.delayed(const Duration(seconds: 1));
      }
      tell(sent / f.bytes);
    }
    return at;
  }
  static const _piece = 1 << 20;
  Future<Copy> bringEnd(String at, String password) async => Copy(await _do('POST', at, {'password': password}));

  // ---- keys and messages

  Future<(List<KeyOf>, List<(String, String)>)> keys() async { final m = await _get('/v1/care/keys'); return ([for (final k in _list(m['keys'])) KeyOf(k)], [for (final r in _list(m['rights'])) (_s(r['id']), _s(r['words']))]); }

  /// Gives the key itself, which is shown only now.
  Future<String> makeKey(String name, Set<String> rights) async => _s((await _do('POST', '/v1/care/keys', {'name': name, 'rights': [...rights]}))['key']);
  Future<void> dropKey(KeyOf k) => _do('DELETE', '/v1/care/keys/${_in(k.id)}');

  Future<(List<Hook>, List<(String, String)>)> hooks() async { final m = await _get('/v1/care/hooks'); return ([for (final h in _list(m['hooks'])) Hook(h)], [for (final e in _list(m['events'])) (_s(e['id']), _s(e['words']))]); }

  /// Gives the secret with which messages are signed, which is shown only now.
  Future<String> makeHook({required String name, required String url, required String form, String key = '', required Set<String> events}) async =>
    _s((await _do('POST', '/v1/care/hooks', {'name': name, 'url': url, 'form': form, if (key.isNotEmpty) 'key': key, 'events': [...events]}))['secret']);
  Future<void> changeHook(Hook h, Map<String, Object> to) => _do('PUT', '/v1/care/hooks/${_in(h.id)}', to);
  Future<void> dropHook(Hook h) => _do('DELETE', '/v1/care/hooks/${_in(h.id)}');

  /// Null when it arrived, else why not.
  Future<String?> testHook(Hook h) async { final m = await _do('POST', '/v1/care/hooks/${_in(h.id)}/test'); return m['ok'] == true ? null : _s(m['words']); }

  // ---- plug-ins

  Future<(List<PluginOf>, List<(String, String)>)> plugins() async { final m = await _get('/v1/plugins'); return ([for (final p in _list(m['plugins'])) PluginOf(p)], [for (final r in _list(m['rights'])) (_s(r['id']), _s(r['words']))]); }

  /// It is asked what it is, and is off until somebody agrees. The secret is shown only now.
  Future<(PluginOf, String)> addPlugin(String url) async { final m = await _do('POST', '/v1/plugins', {'url': url}); return (PluginOf(m), _s(m['secret'])); }
  Future<PluginOf> changePlugin(PluginOf p, Map<String, Object> to) async => PluginOf(await _do('PUT', '/v1/plugins/${_in(p.id)}', to));
  Future<PluginOf> againPlugin(PluginOf p) async => PluginOf(await _do('POST', '/v1/plugins/${_in(p.id)}/again'));
  Future<String> newPluginSecret(PluginOf p) async => _s((await _do('POST', '/v1/plugins/${_in(p.id)}/secret'))['secret']);
  Future<void> dropPlugin(PluginOf p) => _do('DELETE', '/v1/plugins/${_in(p.id)}');

  // ---- guests

  Future<List<GuestLink>> guests() async => [for (final g in _list((await _get('/v1/guests'))['guests'])) GuestLink(g)];

  /// The link, which is shown only now, and whether it works from anywhere.
  Future<({String link, bool outside})> invite(String item, {required int days, required int most}) async { final m = await _do('POST', '/v1/guests', {'item': item, 'days': days, 'most': most}); return (link: _s(m['link']), outside: m['outside'] == true); }
  Future<void> takeBack(GuestLink g) => _do('DELETE', '/v1/guests/${_in(g.id)}');

  // ---- admins, away from home

  Future<void> setAdmin(String who, bool on) async { await home.request('PUT', '/v1/admins/${_in(who)}', {'admin': on}); await home.sync(); }

  Future<Away> away() async => Away(await _get('/v1/away${await _tail()}'));
  Future<Away> setOwn({required String address, required bool on, required List<String> proxies}) async => Away(await _do('PUT', '/v1/away', {'own': {'address': address, 'on': on, 'proxies': proxies}}));

  /// Whether Tailscale is on, on this device: it has an address of Tailscale's own numbers. Off and not there look the same, and a browser cannot know.
  static Future<bool> tailscale() async {
    if (kIsWeb || alone) return false;
    try {
      for (final n in await NetworkInterface.list(type: InternetAddressType.IPv4)) { for (final a in n.addresses) { if (a.rawAddress case [100, final b, _, _] when b >= 64 && b < 128) return true; } }
    } catch (_) { /* the system does not say */ }
    return false;
  }
  static Future<String> _tail() async => kIsWeb ? '' : '?tailscale=${await tailscale() ? 'on' : 'none'}';
}

/// A file somebody chose, read in pieces.
class CareFile {
  const CareFile(this.name, this.bytes, this.read);
  final String name;
  final int bytes;
  final Future<Uint8List> Function(int from, int to) read;
}

/// Files that go to Home or come from it, for which its address is enough. The browser (lib/main_web.dart) and the tests put something else in their place.
abstract final class CareFiles {
  static Future<bool> Function(String url, String name) save = (url, name) async {
    final c = _client();
    try {
      final r = await (await c.getUrl(Uri.parse(url))).close();
      if (r.statusCode != 200) throw Homes.refusal(const {'why': 'ticket'});
      return await FilePicker.saveFileFromStream(fileName: name, data: r.map((b) => b is Uint8List ? b : Uint8List.fromList(b))) != null;
    } on IOException { throw const NoHome(code: 'away', words: 'LectusPlay Home does not answer.'); } finally { c.close(force: true); }
  };

  /// A text for whoever helps.
  static Future<bool> Function(String name, String text) saveText = (name, text) async => await FilePicker.saveFile(fileName: name, bytes: utf8.encode(text), mimeType: 'text/plain') != null;

  static Future<CareFile?> Function() open = () async {
    final f = await FilePicker.pickFile();
    if (f == null) return null;
    if (kIsWeb || f.path == null) { final b = await f.readAsBytes(); return CareFile(f.name, b.length, (from, to) async => Uint8List.sublistView(b, from, to)); }
    final file = File(f.path!);
    return CareFile(f.name, await file.length(), (from, to) async { final o = await file.open(); try { await o.setPosition(from); return await o.read(to - from); } finally { await o.close(); } });
  };

  static Future<(int, Object?)> Function(String url, Uint8List piece) put = (url, piece) async {
    final c = _client();
    try {
      final q = await c.putUrl(Uri.parse(url));
      q..contentLength = piece.length..add(piece);
      final r = await q.close(), t = await r.transform(utf8.decoder).join();
      Object? j;
      try { j = jsonDecode(t); } on FormatException { /* no answer of Home */ }
      return (r.statusCode, j);
    } finally { c.close(force: true); }
  };

  /// Straight to Home, past any proxy of the system.
  static HttpClient _client() => HttpClient()..connectionTimeout = const Duration(seconds: 10)..findProxy = (_) => 'DIRECT';
}
