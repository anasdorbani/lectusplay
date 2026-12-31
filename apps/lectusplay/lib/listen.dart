import 'dart:async';

import 'data.dart';
import 'engine.dart';
import 'home_sync.dart';
import 'kept_music.dart';
import 'limits.dart';
import 'music.dart';
import 'sound.dart';

/// Joins what sounds with the rest of the app: Home gives the music, a film and a song never play together, and the last albums are remembered.
void listen(Library lib) {
  music = Music(lib is HomeHost ? (lib as HomeHost).home : null, () => lib.me.id, kept: () => lib.downs.songs);
  KeptMusic.pictureOut = HomeSync.pictureOut;
  sound = Sound((l) => music.tickets(l), file: (s) => music.kept.file(s))..tell = _tell..over = () => lib is Limits && ((lib as Limits).hearLeft ?? const Duration(days: 1)) <= Duration.zero ? 'That’s it for today.' : null;
  sound.addListener(_quiet);
  deck.addListener(() { if (deck.playing != null && sound.playing) sound.run(false); });
}

var _on = false;
void _quiet() {
  if (sound.playing && !_on && deck.playing != null) deck.close();
  _on = sound.playing;
}

/// Hears the places of audiobooks and podcasts, to keep them.
void Function(Heard h)? keepPlace;

void _tell(Heard h) {
  if (sound.long) keepPlace?.call(h);
  final full = _ear.hears('${h.song.id} ${h.song.file}', h.at, h.length, over: h.over) && !sound.long, kept = music.kept;
  // Home counts what was heard; without its answer that is kept here, and the music goes on.
  // One after the other, or the end of a file could come after the beginning of the next, and the place would be wrong.
  final m = music;
  _telling = _telling.then((_) => m.plays(h.song, h.at, on: h.on, over: h.over)).catchError((_) { if (full) kept.heard(h.song); });
}
Future<void> _telling = Future.value();
final _ear = Ear();

/// The albums and lists somebody played last, the newest first, for "Continue". They go with the person to all devices.
abstract final class Lately {
  static const _most = 20;
  static List<String> of(Library lib) => [for (final s in lib.choice('heard', '').split(' ')) if (s.isNotEmpty) s];
  static void add(Library lib, String id) {
    final l = of(lib);
    if (id.isEmpty || l.firstOrNull == id) return;
    lib.choose('heard', [id, ...l.where((x) => x != id)].take(_most).join(' '));
  }
}
