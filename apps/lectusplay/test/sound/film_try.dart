import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/demo.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/engines/keys.dart';
import 'package:lectusplay/engines/media3.dart';
import 'package:lectusplay/engines/mpv.dart';
import 'package:lectusplay/main.dart';
import 'package:lectusplay/screens/player.dart';

// A small app for tests/film_keys.py: the real player with its page shows an episode of a sample show, and every change is a line in the log. The films come from FILMS, an address without a slash at its end.
class Films extends Demo {
  @override
  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false}) async {
    final p = await super.open(item: item, episode: episode, channel: channel, version: version, fromStart: true);
    return Playing('${const String.fromEnvironment('FILMS')}/${episode?.number ?? 1}.mkv', title: p.title, note: p.note, item: item, episode: episode, channel: channel);
  }
}

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  if (Platform.isAndroid) { Media3Engine.start(); } else { MpvEngine.start(); }
  startKeys();
  final clock = Stopwatch()..start(), lib = Films(), show = Demo.showsAll[0], all = await lib.episodes(show, 1);
  void say(String s) => debugPrint('TRY ${clock.elapsedMilliseconds} $s');
  var was = '';
  Timer.periodic(const Duration(milliseconds: 100), (_) {
    final e = deck.engine;
    if (e == null || !deck.ready) return;
    final now = 'now ${deck.playing?.episode?.number} ${e.failure ?? (e.waiting ? 'waits' : e.playing ? 'plays' : 'rests')}';
    if (now != was) { was = now; say('$now at ${e.position.inMilliseconds}'); }
  });
  runApp(LectusPlay(library: lib, home: PlayerScreen(await lib.open(item: show, episode: all[0]))));
}
