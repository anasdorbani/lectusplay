import 'dart:js_interop';

import 'package:web/web.dart' as web;

import '../keys.dart';

void startKeys() { Keys.make = WebKeys.new; Buttons.start(); }

/// The browser shows what plays outside its window too, and sends the media keys and the buttons of a headset here.
class WebKeys extends SystemKeys {
  WebKeys() {
    void key(String name, void Function(_Asked d) f) { try { _session.setActionHandler(name, ((_Asked d) => f(d)).toJS); } catch (_) { /* an older browser */ } }
    key('play', (_) => pressed?.call('run', true));
    key('pause', (_) => pressed?.call('run', false));
    key('nexttrack', (_) => pressed?.call('next'));
    key('previoustrack', (_) => pressed?.call('previous'));
    key('seekto', (d) => pressed?.call('seek', Duration(milliseconds: ((d.seekTime ?? 0) * 1000).round())));
  }
  web.MediaSession get _session => web.window.navigator.mediaSession;
  Now? _now;

  @override
  void shows(Now n) {
    _now = n;
    _session.metadata = web.MediaMetadata(web.MediaMetadataInit(title: n.title, artist: n.by, album: n.album, artwork: [if (n.picture.isNotEmpty) web.MediaImage(src: Uri.base.resolve(n.picture).toString())].toJS));
  }

  @override
  void runs(bool on, Duration at, double pace) {
    _session.playbackState = on ? 'playing' : 'paused';
    final long = _now?.length ?? Duration.zero;
    try {
      // Without a length there is no line to draw.
      if (long > Duration.zero && at <= long && pace > 0) { _session.setPositionState(web.MediaPositionState(duration: long.inMilliseconds / 1000, playbackRate: pace, position: at.inMilliseconds / 1000)); } else { _session.setPositionState(); }
    } catch (_) { /* an older browser */ }
  }

  @override
  void gone() { _now = null; _session..metadata = null..playbackState = 'none'; try { _session.setPositionState(); } catch (_) { /* an older browser */ } }
}

/// What a key of the system brings along.
extension type _Asked(JSObject _) implements JSObject {
  external double? get seekTime;
}
