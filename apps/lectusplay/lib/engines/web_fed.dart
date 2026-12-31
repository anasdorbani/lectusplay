part of 'web.dart';

/// What is in a film, as Home read it from its first bytes (apps/home/src/watch/inside.rs).
class _Inside {
  _Inside(Map<String, dynamic> m) : kind = m['kind'] as String, picture = m['picture'] as String, length = Duration(milliseconds: (m['length'] as num).toInt()), code = (m['code'] as num).toInt(), changes = m['with'] == true,
    sounds = [for (final s in m['sounds'] as List) (codec: '${(s as Map)['codec']}', lang: '${s['lang']}', name: '${s['name']}', channels: (s['channels'] as num).toInt())];
  final String kind, picture;
  final Duration length;

  /// What the service answered, and whether Home can make another sound of it.
  final int code;
  final bool changes;
  final List<({String codec, String lang, String name, int channels})> sounds;

  static const _pictures = {'h264': 'avc1.640033', 'hevc': 'hvc1.2.4.L153.B0', 'av1': 'av01.0.12M.10', 'vp9': 'vp09.02.51.10'};
  static const _heard = {'aac', 'mp3', 'opus', 'vorbis', 'flac', 'pcm', ''}, _asked = {'ac3': 'ac-3', 'eac3': 'ec-3'};
  static bool _can(String type) { try { return globalContext.has('MediaSource') && web.MediaSource.isTypeSupported(type); } catch (_) { return false; } }

  /// The pictures this browser plays in a channel, for Home, which makes H.264 of all others.
  static final shown = ['h264', for (final MapEntry(:key, :value) in _pictures.entries) if (key != 'h264' && _can('video/mp4; codecs="$value"')) key].join(',');

  /// Whether this browser shows the picture; what nobody knows is worth a try.
  bool get seen => picture.isEmpty || picture == 'vp8' || switch (_pictures[picture]) { final c? => _can('video/mp4; codecs="$c"') || _video.canPlayType('video/mp4; codecs="$c"').isNotEmpty, _ => false };
  static final _video = web.HTMLVideoElement();
  bool heard(int n) => n >= sounds.length || _heard.contains(sounds[n].codec) || _asked[sounds[n].codec] != null && _can('audio/mp4; codecs="${_asked[sounds[n].codec]}"');

  /// What Home sends when it changes the sound, null when it can't be done.
  String? get fed {
    final p = _pictures[picture];
    return changes && p != null && _can('video/mp4; codecs="$p"') ? p : null;
  }
}

/// A film that comes from Home with another sound. A <video> cannot seek in that by itself, so it is given to it piece by piece, never much more than it needs.
class _Fed {
  _Fed(this.video, this.type, this.length, this.at, {required this.failed}) {
    _source.onsourceopen = ((web.Event _) {
      if (_over || _ready.isCompleted) return;
      if (length > Duration.zero) _source.duration = length.inMilliseconds / 1000;
      _ready.complete();
    }).toJS;
  }
  final web.HTMLVideoElement video;

  /// The codec of the picture.
  final String type;
  final Duration length;

  /// The address from a place on.
  final String Function(Duration from) at;
  final void Function() failed;
  final _source = web.MediaSource();
  web.SourceBuffer? _to;
  web.AbortController? _stop;
  String _url = '';
  bool _over = false;
  int _turn = 0;
  Future<void> _last = Future.value();
  /// Requests that are sent right after each other may arrive the other way round, so each has a number.
  static int turn() => _number = max(_number + 1, DateTime.now().millisecondsSinceEpoch);
  static int _number = 0;
  static const _ahead = 60.0, _behind = 60.0;

  final _ready = Completer<void>();

  void start(Duration from) { _url = web.URL.createObjectURL(_source); video.src = _url; unawaited(_read(from)); }

  /// The browser wants to be told whether there is a sound, and only the beginning of what comes says it for sure.
  Future<void> _begin(Uint8List b) async {
    await _ready.future;
    if (_over || _to != null) return;
    final sound = _has(b, 0x6d703461); // mp4a
    _to = _source.addSourceBuffer('video/mp4; codecs="$type${sound ? ', mp4a.40.2' : ''}"');
  }

  static bool _has(Uint8List b, int word) {
    for (var i = 0; i + 4 <= b.length && i < 1 << 16; i++) { if ((b[i] << 24 | b[i + 1] << 16 | b[i + 2] << 8 | b[i + 3]) == word) return true; }
    return false;
  }

  void end() { _over = true; _turn++; _stop?.abort(); web.URL.revokeObjectURL(_url); }

  (double, double)? _around(double t) {
    final b = video.buffered;
    for (var i = 0; i < b.length; i++) { if (b.start(i) <= t + .1 && t < b.end(i) - .1) return (b.start(i), b.end(i)); }
    return null;
  }

  void seek(double to) {
    video.currentTime = to;
    if (_to != null && _around(to) != null) return;
    _turn++;
    _stop?.abort();
    unawaited(_read(Duration(milliseconds: (to * 1000).round())));
  }

  /// One change after the other, as the browser wants it.
  Future<void> _do(void Function(web.SourceBuffer) f) => _last = _last.catchError((_) {}).then((_) async {
    if (_over) return;
    final to = _to!, done = Completer<void>();
    to.onupdateend = ((web.Event _) { if (!done.isCompleted) done.complete(); }).toJS;
    f(to);
    if (to.updating) await done.future;
  });

  Future<void> _read(Duration from) async {
    final mine = ++_turn, stop = _stop = web.AbortController();
    bool old() => mine != _turn || _over;
    try {
      if (_to != null && video.buffered.length > 0) await _do((b) { b.abort(); b.remove(0, double.infinity); });
      if (old()) return;
      final r = await web.window.fetch(at(from).toJS, web.RequestInit(signal: stop.signal)).toDart;
      if (!r.ok) throw StateError('${r.status}');
      final reader = r.body!.getReader() as web.ReadableStreamDefaultReader;
      var head = BytesBuilder(copy: false), whole = false;
      while (!old()) {
        final part = await reader.read().toDart;
        if (old()) return;
        if (part.done) {
          // Cut in the middle: whoever plays it opens it again there.
          final left = length.inMilliseconds / 1000 - (_around(video.currentTime)?.$2 ?? 0);
          if (length > Duration.zero && left > 5 + length.inSeconds * .02) throw StateError('cut');
          await _last.catchError((_) {});
          if (!old() && _source.readyState == 'open') _source.endOfStream();
          return;
        }
        var bytes = part.value as JSUint8Array;
        if (!whole) {
          // The beginning may come in pieces, and only all of it says what follows: up to the first "moof".
          head.add(bytes.toDart);
          final b = head.toBytes();
          whole = b.length > 1 << 20 || _has(b, 0x6d6f6f66);
          if (!whole) continue;
          await _begin(b);
          if (old()) return;
          bytes = b.toJS; head = BytesBuilder(copy: false);
        }
        final now = video.currentTime;
        if (video.buffered.length > 0 && now - video.buffered.start(0) > _behind * 2) await _do((b) => b.remove(0, now - _behind));
        try { await _do((b) => b.appendBuffer(bytes)); } catch (_) {
          // It is full: what was seen goes, and then it is tried once more.
          if (old()) return;
          await _do((b) => b.remove(0, max(.1, video.currentTime - 5)));
          await _do((b) => b.appendBuffer(bytes));
        }
        while (!old() && ((_around(video.currentTime)?.$2 ?? 0) - video.currentTime) > _ahead) { await Future<void>.delayed(const Duration(milliseconds: 250)); }
      }
    } catch (_) {
      if (!old()) failed();
    }
  }
}
