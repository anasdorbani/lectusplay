// Tries Apple's own player beside the usual one, with film.mkv and film.m3u8 from a server at AT: flutter build ios --simulator -t tool/air_try.dart
import 'dart:async';
import 'package:flutter/widgets.dart';
import 'package:lectusplay/data.dart';
import 'package:lectusplay/engine.dart';
import 'package:lectusplay/engines/apple.dart';
import 'package:lectusplay/engines/mpv.dart';

const from = String.fromEnvironment('AT', defaultValue: 'http://127.0.0.1:8123');
void say(String s) => debugPrint('TRY $s');
Future<void> s(num n) => Future<void>.delayed(Duration(milliseconds: (n * 1000).round()));
String now() { final e = deck.engine; return '${e.runtimeType} at ${e?.position.inMilliseconds} of ${e?.length.inSeconds}, playing ${e?.playing}, waiting ${e?.waiting}, floating ${e?.floating}, size ${e?.size}, ${e?.pictureCodec}/${e?.soundCodec}, failure ${e?.failure}'; }

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  MpvEngine.start(); AppleEngine.start();
  runApp(Directionality(textDirection: TextDirection.ltr, child: ListenableBuilder(listenable: deck, builder: (_, _) => deck.engine?.view() ?? const SizedBox())));
  await s(2);
  say('can ${AppleEngine.can}, floats ${AppleEngine.floats}');
  Future<Way> way(Playing p) async => (url: p.url.replaceFirst('.mkv', '.m3u8'), headers: const <String, String>{});
  deck.play(const Playing('$from/film.mkv', title: 'Film', from: Duration(seconds: 20)));
  await s(6); say('usual: ${now()}');
  deck.over(AppleEngine.new, await way(deck.playing!), way);
  await s(5); say('apple: ${now()}, sounds ${deck.engine!.sounds.map((t) => t.name)}');
  deck.engine!.seek(const Duration(seconds: 60)); await s(2); say('sought: ${now()}');
  deck.engine!.pause(); await s(1); final a = deck.engine!.position; await s(1); say('paused: ${deck.engine!.position == a}, ${now()}');
  deck.engine!.play(); await s(1);
  if (AppleEngine.floats) { await deck.engine!.float(); await s(4); say('small window: ${now()}'); }
  deck.back('over'); await s(6); say('back: ${now()}, word ${deck.word}');
  deck.over(AppleEngine.new, (url: '$from/film.mkv', headers: const {}), way); await s(6); say('what it cannot play: ${now()}, word ${deck.word}');
  deck.close(); await deck.quiet(); say('done');
}
