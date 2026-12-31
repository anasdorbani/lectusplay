import 'dart:async';

import 'package:flutter/widgets.dart';

import 'casts.dart';
import 'go.dart' show whyNot;
import 'listen.dart';
import 'music.dart';
import 'shelf.dart';
import 'sound.dart';

/// Something that is heard for hours: an audiobook, or an episode of a podcast.
class Tale {
  const Tale({required this.id, required this.name, this.by = '', this.cover = '', this.length = Duration.zero, this.at = Duration.zero, this.done = false, this.chapters = const [], this.files = const [], this.episode, this.book});
  Tale.of(Book b) : this(id: b.id, name: b.name, by: b.author, cover: b.cover, length: b.length, at: b.at, done: b.done, chapters: b.chapters, files: b.files, book: b);
  Tale.cast(CastEpisode e) : this(id: e.id, name: e.name, by: e.podcast, cover: e.cover, length: e.length, at: e.at, done: e.done, chapters: e.chapters, episode: e);
  final String id, name, by, cover;
  final Duration length, at;
  final bool done;

  /// Their names, and where in the whole of it they begin.
  final List<(String, Duration)> chapters;

  /// The numbers and lengths of its files, when there are several.
  final List<(String, Duration)> files;
  final CastEpisode? episode;
  final Book? book;
}

/// What is read aloud: one thing with its chapters, whether it is one file or many. [sound] plays it, and tells Home the place.
class Aloud extends ChangeNotifier {
  Tale? tale;
  AtHome? home;

  /// Home is fetching the episode; [part] is how far it is, null while nobody knows.
  bool fetching = false;
  double? part;

  /// Why it does not come.
  String? problem;
  bool _over = false;
  int _turn = 0;
  Duration _want = Duration.zero;

  /// How often Home is asked how far an episode is.
  static Duration often = const Duration(seconds: 1);

  /// It is what [sound] has now.
  bool get on => tale != null && sound.long && sound.song?.id == tale!.id;
  bool get playing => on && sound.playing;
  bool get waiting => fetching || on && sound.waiting;
  String? get wrong => problem ?? (on ? sound.problem : null);

  /// Where a file begins in the whole of it.
  Duration _start(int file) => tale!.files.take(file).fold(Duration.zero, (a, f) => a + f.$2);
  Duration get length => tale == null ? Duration.zero : tale!.length > Duration.zero ? tale!.length : on ? sound.length : Duration.zero;
  Duration get at => !on ? _want : _over ? length : _start(sound.place) + sound.position;

  List<(String, Duration)> get chapters => tale?.chapters ?? const [];

  /// The number of the chapter, -1 without any.
  int get chapter => chapters.lastIndexWhere((c) => c.$2 <= at + const Duration(milliseconds: 300)).clamp(chapters.isEmpty ? -1 : 0, chapters.length);
  Duration end(int chapter) => chapter < 0 || chapter + 1 >= chapters.length ? length : chapters[chapter + 1].$2;

  /// Begins [t], or goes on where this person was. An episode is fetched first.
  Future<void> play(AtHome home, Tale t, {Duration? from, double pace = 1, void Function(BuildContext context)? page}) async {
    final mine = ++_turn, same = on && tale!.id == t.id;
    if (!same && sound.playing) sound.run(false);
    this.home = home; tale = t; problem = null; part = null; _over = false; _page = page; _pace = pace;
    _want = from ?? (t.done ? Duration.zero : t.at);
    if (t.length > Duration.zero && _want > t.length - const Duration(seconds: 5)) _want = Duration.zero;
    fetching = t.episode != null;
    notifyListeners();
    if (t.episode != null) {
      try {
        for (var s = await home.coming(t.id, now: true); !s.here; s = await home.coming(t.id)) {
          if (mine != _turn) return;
          part = s.part; if (s.why.isNotEmpty) { problem = s.why; fetching = false; }
          notifyListeners();
          if (s.why.isNotEmpty) return;
          await Future<void>.delayed(often);
          if (mine != _turn) return;
        }
        // Only now its length and its chapters are known for certain.
        if (!t.episode!.here) { final e = await home.theEpisode(t.id); if (mine == _turn) tale = Tale.cast(e); }
      } catch (e) { if (mine == _turn) { problem = whyNot(e); fetching = false; notifyListeners(); } return; }
      if (mine != _turn) return;
      fetching = false;
    }
    await _open(_want);
  }
  void Function(BuildContext context)? _page;
  double _pace = 1;

  Future<void> _open(Duration whole) {
    final t = tale!;
    keepPlace = _heard;
    _over = false; _stop = null;
    Song song([String file = '', Duration? length]) => Song(id: t.id, name: t.name, file: file, by: [if (t.by.isNotEmpty) By(t.by, '')], album: t.by, cover: t.cover, length: length ?? t.length);
    final many = t.files.length > 1, n = many ? _file(whole) : 0;
    final f = sound.play([if (many) for (final (id, l) in t.files) song(id, l) else song()], from: n, at: whole - (many ? _start(n) : Duration.zero), long: true, pace: _pace, page: _page);
    notifyListeners();
    return f;
  }

  int _file(Duration whole) { var n = 0; while (n + 1 < tale!.files.length && _start(n + 1) <= whole) { n++; } return n; }
  void _heard(Heard h) {
    if (!h.over || !on) return;
    if (sound.place == sound.queue.length - 1) { _over = true; notifyListeners(); } else { scheduleMicrotask(_arm); }
  }

  /// Stops asking for an episode that is on its way.
  void leave() { _turn++; fetching = false; notifyListeners(); }

  void toggle() {
    if (tale == null) return;
    if (fetching) return leave();
    if (!on || _over || problem != null) { unawaited(play(home!, tale!, from: _over ? Duration.zero : at, pace: _pace, page: _page)); return; }
    sound.toggle();
  }

  /// Somebody who jumps while it should stop at the end of the chapter means the one they jump to.
  void seek(Duration to) {
    if (tale == null) return;
    final ends = _ends && sleeps;
    if (ends) sleep(null);
    _jump(to);
    if (ends) sleepAtEnd();
  }

  void _jump(Duration to) {
    final last = length - const Duration(seconds: 1), whole = to < Duration.zero ? Duration.zero : length > Duration.zero && to > last ? last : to;
    if (!on) { _want = whole; notifyListeners(); return; }
    final many = tale!.files.length > 1, n = many ? _file(whole) : 0;
    if (n == sound.place && !_over) { sound.seek(whole - (many ? _start(n) : Duration.zero)); return; }
    final quiet = !sound.playing && !sound.waiting && !_over;
    unawaited(_open(whole).then((_) { if (quiet) sound.run(false); }));
  }

  void skip(int seconds) => seek(at + Duration(seconds: seconds));
  void next() { final n = chapter; if (n >= 0 && n + 1 < chapters.length) seek(chapters[n + 1].$2); }

  /// In the first seconds of a chapter the one before, later its beginning.
  void previous() {
    final n = chapter;
    if (n < 0) return seek(Duration.zero);
    seek(at - chapters[n].$2 < const Duration(seconds: 4) && n > 0 ? chapters[n - 1].$2 : chapters[n].$2);
  }

  void speed(double v) { _pace = v; if (on) sound.speed(v); notifyListeners(); }
  double get pace => on ? sound.pace : _pace;

  // ---- a time to stop

  /// Where it stops, when that is in one of the files after this one.
  Duration? _stop;
  bool _ends = false;
  bool get sleeps => _stop != null || sound.sleeps;
  void sleep(Duration? after) { _stop = null; _ends = false; sound.sleep(after); notifyListeners(); }

  /// Silence at the end of the chapter, or of the whole when it has none.
  void sleepAtEnd() {
    if (!on) return;
    sleep(null);
    _ends = true; _stop = end(chapter);
    _arm(); notifyListeners();
  }
  void _arm() {
    final s = _stop, last = sound.place >= sound.queue.length - 1;
    if (s == null || !on || !last && s > _start(sound.place + 1)) return;
    _stop = null; sound.sleepAt(s - _start(sound.place));
  }
}

final aloud = Aloud();
