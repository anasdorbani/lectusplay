import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/engines/media3_sound.dart';
import 'package:lectusplay/engines/mpv.dart';
import 'package:lectusplay/engines/mpv_sound.dart';
import 'package:lectusplay/music.dart';
import 'package:lectusplay/sound.dart';

// A small app for tests/sound_android.py and tests/sound_linux.py: music by the real player of the system, from a real Home, and every change as a line in the log. It has no page.
const at = String.fromEnvironment('HOME_AT');

Future<dynamic> ask(String method, String path, String token, [Object? body]) async {
  final c = HttpClient();
  try {
    final q = await c.openUrl(method, Uri.parse('$at$path'));
    q.headers.set('Authorization', 'Bearer $token');
    q.headers.set('Host', '10.0.2.2:18444'); // without a network Home knows no address of its own
    final b = utf8.encode(body == null ? '' : jsonEncode(body));
    q..contentLength = b.length..add(b);
    return jsonDecode(await utf8.decoder.bind(await q.close()).join());
  } finally { c.close(); }
}

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  if (Platform.isAndroid) { Media3Sounder.start(); } else { MpvEngine.start(); MpvSounder.start(); }
  final clock = Stopwatch()..start();
  void say(String s) => debugPrint('TRY ${clock.elapsedMilliseconds} $s'); // ignore: avoid_print
  runApp(const ColoredBox(color: Colors.black));
  final joined = await ask('POST', '/v1/setup', '', {...jsonDecode(utf8.decode(base64.decode(const String.fromEnvironment('LOGIN')))) as Map, 'device': {'id': 'aabbccdd00112233', 'name': 'Phone', 'kind': 'phone'}});
  final token = joined['token'] as String;
  await ask('POST', '/v1/library/folders', token, {'name': 'Music', 'path': const String.fromEnvironment('SONGS'), 'kind': 'music'});
  List<Song> songs = const [];
  while (songs.length < 3 || songs.any((s) => s.length == Duration.zero)) {
    await Future<void>.delayed(const Duration(milliseconds: 500));
    final j = await ask('GET', '/media/Items?recursive=true&includeItemTypes=Audio&sortBy=SortName', token) as Map;
    songs = [for (final m in (j['Items'] as List).cast<Map>()) if (!'${m['Name']}'.startsWith('Kind')) Music.song(m.cast<String, dynamic>(), at)];
  }
  final sound = Sound((l) async {
    say('asks ${l.map((s) => s.name).join('|')}');
    final a = await ask('POST', '/v1/tickets', token, {'items': [for (final s in l) {'item': s.id}], 'profile': {'DirectPlayProfiles': [{'Type': 'Audio', 'Container': 'flac', 'AudioCodec': 'flac'}, {'Type': 'Audio', 'Container': 'mp3', 'AudioCodec': 'mp3'}]}}) as Map;
    return [for (final m in (a['items'] as List).cast<Map>()) Ticket(Music.from(at, m['url'] as String), picture: Music.from(at, m['picture'] as String))];
  });
  var was = '';
  sound.addListener(() {
    final now = '${sound.song?.name} ${sound.playing ? 'plays' : 'rests'}${sound.waiting ? ' waits' : ''}${sound.problem == null ? '' : ' ${sound.problem}'}';
    if (now != was) { was = now; say('now $now at ${sound.position.inMilliseconds}'); }
  });
  Timer.periodic(const Duration(seconds: 5), (_) => say('at ${sound.song?.name} ${sound.position.inMilliseconds} of ${sound.length.inMilliseconds}'));
  sound.repeat(Again.all);
  await sound.play([...songs, ...songs, ...songs], album: true);
}
