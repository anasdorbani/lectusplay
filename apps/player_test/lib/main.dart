// Opens every kind of stream LectusPlay needs and checks, from the player's own numbers, that it really plays. Results go to the test server.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:media_kit/media_kit.dart';
import 'package:media_kit_video/media_kit_video.dart';

const server = String.fromEnvironment('SERVER', defaultValue: 'http://127.0.0.1:8097');

class Case {
  final String name, path, video, audio;
  final int width, channels;
  final bool live;
  final double? seek;
  const Case(this.name, this.path, this.audio, {this.video = 'h264', this.width = 1280, this.channels = 2, this.live = false, this.seek = 8});
}

const cases = [
  Case('live TS, H.264 + AAC', '/live/aac.ts', 'aac', live: true, seek: null),
  Case('live TS, H.264 + MP2', '/live/mp2.ts', 'mp2', live: true, seek: null),
  Case('HLS live', '/live/hls.m3u8', 'aac', live: true, seek: null),
  Case('HLS film', '/media/hls/index.m3u8', 'aac'),
  Case('MKV H.264 + AC3 5.1', '/media/ac3.mkv', 'ac3', channels: 6),
  Case('MKV H.264 + E-AC3 5.1', '/media/eac3.mkv', 'eac3', channels: 6),
  Case('MKV H.264 + DTS 5.1', '/media/dca.mkv', 'dts', channels: 6),
  Case('MKV H.264 + TrueHD 5.1', '/media/truehd.mkv', 'truehd', channels: 6),
  Case('MKV HEVC 10-bit 1080p + AAC', '/media/hevc10.mkv', 'aac', video: 'hevc', width: 1920),
  Case('MKV HEVC 10-bit 4K + AAC', '/media/hevc4k.mkv', 'aac', video: 'hevc', width: 3840),
  Case('MP4, seek over HTTP', '/media/mp4.mp4', 'aac'),
];

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  MediaKit.ensureInitialized();
  runApp(const TestApp());
}

class TestApp extends StatefulWidget {
  const TestApp({super.key});
  @override
  State<TestApp> createState() => _TestAppState();
}

class _TestAppState extends State<TestApp> {
  late final player = Player(configuration: PlayerConfiguration(title: 'player_test', logLevel: MPVLogLevel.warn, libass: config['libass'] == true));
  // No graphics card in the Linux test container, so don't try one: each failed try is reported as an error even though software then takes over.
  late final video = VideoController(player, configuration: VideoControllerConfiguration(vo: config['vo'] as String?, hwdec: config['hwdec'] as String? ?? (Platform.isLinux ? 'no' : null)));
  final http = HttpClient();
  String only = '';
  Map config = {};
  bool ready = false;
  final results = <Map<String, Object?>>[];
  final errors = <String>[], warnings = <String>[];
  String status = 'Starting';
  final screen = GlobalKey();
  Uint8List lastFrame = Uint8List(0);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => run());
  }

  // ---- the player's own numbers
  Future<String> prop(String name) => (player.platform as NativePlayer).getProperty(name);
  Future<double> num_(String name) async => double.tryParse(await prop(name)) ?? 0;
  Future<Map> get(String path) async => jsonDecode(await utf8.decodeStream(await (await http.getUrl(Uri.parse('$server$path'))).close())) as Map;
  Future<void> post(String path, Object body) async {
    if (body is Uint8List) body = base64Encode(body);
    final q = await http.postUrl(Uri.parse('$server$path'));
    final b = utf8.encode(body is String ? body : jsonEncode(body));
    q.contentLength = b.length;
    q.add(b);
    await (await q.close()).drain<void>();
  }

  Future<int?> until(Future<bool> Function() ok, {int ms = 20000}) async {
    final w = Stopwatch()..start();
    while (w.elapsedMilliseconds < ms) {
      if (await ok()) return w.elapsedMilliseconds;
      await Future<void>.delayed(const Duration(milliseconds: 15));
    }
    return null;
  }

  Future<bool> moving() async => await prop('core-idle') == 'no' && await prop('vo-configured') == 'yes' && await prop('time-pos') != '';

  /// The second written in the picture itself (five squares), read from what is on the screen now; null if it can't be read cleanly.
  /// The squares and the black between them are checked at many points, so a torn or wrongly coloured picture is refused.
  Future<int?> seen() async {
    final box = screen.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final img = await box.toImage(pixelRatio: 1280 / box.size.width);
    final px = (await img.toByteData())!, scale = img.width / (player.state.width ?? 1280);
    int light(double x, double y) {
      final i = ((y * scale).round() * img.width + (x * scale).round()) * 4;
      return (px.getUint8(i) + px.getUint8(i + 1) + px.getUint8(i + 2)) ~/ 3;
    }
    var sum = 0, clean = true;
    for (var k = 0; k < 5; k++) {
      final inside = [for (var y = 22.0; y < 80; y += 3) for (final x in [26.0, 50.0, 74.0]) light(k * 100 + x, y)]..sort();
      final between = [for (var y = 22.0; y < 80; y += 3) light(k * 100 + 100, y)]..sort();
      final on = inside[inside.length ~/ 2] > 128;
      if (on) sum += 1 << k;
      if (on ? inside.first < 190 : inside.last > 60) clean = false;
      if (k < 4 && between.last > 90) clean = false;                               // the black strip ends after the fifth square
    }
    final w = img.width, h = img.height, red = (h ~/ 2 * w + 20) * 4;               // the test picture's first bar is red
    if (px.getUint8(red) < 180 || px.getUint8(red + 1) > 90) clean = false;
    if (!clean) lastFrame = (await img.toByteData(format: ui.ImageByteFormat.png))!.buffer.asUint8List();
    img.dispose();
    return clean ? sum : null;
  }

  Future<void> say(String s) async {
    setState(() => status = s);
    await post('/note', s);
  }

  Future<Map<String, Object?>> open(String path) async {
    await player.stop();                                    // start from nothing, so the time to the first frame is honest
    await until(() async => await prop('idle-active') == 'yes', ms: 3000);
    errors.clear();
    warnings.clear();
    await get('/reset');
    final from = (await get('/time'))['t'];
    unawaited(player.open(Media('$server$path')));
    final first = await until(moving);
    return {'from': from, 'first_frame_ms': first};
  }

  Future<void> check(Case c) async {
    await say(c.name);
    final fail = <String>[];
    final r = <String, Object?>{'name': c.name};
    void need(bool ok, String what) => ok ? null : fail.add(what);
    try {
      r.addAll(await open(c.path));
      need(r['first_frame_ms'] != null, 'never started');
      await Future<void>.delayed(const Duration(milliseconds: 1500));
      // Small steps, added up: a live channel may jump to a new clock (HLS discontinuity), and that jump is not playing time.
      Future<List<double>> look() async => [await num_('time-pos'), await num_('audio-pts'), await num_('estimated-vf-fps')];
      var a = await look(), moved = 0.0, sound = 0.0;
      final fps = <double>[], w = Stopwatch()..start();
      while (w.elapsedMilliseconds < 3000) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
        final b = await look();
        if ((b[0] - a[0]).abs() < 1) moved += b[0] - a[0];
        if ((b[1] - a[1]).abs() < 1) sound += b[1] - a[1];
        fps.add(b[2]);
        a = b;
      }
      fps.sort();
      final secs = w.elapsedMilliseconds / 1000;
      r['time_moved'] = double.parse(moved.toStringAsFixed(2));
      r['decoded_fps'] = double.parse(fps[fps.length ~/ 2].toStringAsFixed(1));          // measured from frames that came out of the decoder
      r['over_seconds'] = secs;
      r['audio_moved'] = double.parse(sound.toStringAsFixed(2));
      r['video'] = await prop('video-format');
      r['size'] = '${player.state.width}x${player.state.height}';
      r['pixels'] = await prop('video-params/pixelformat');
      r['hw_pixels'] = await prop('video-params/hw-pixelformat');
      r['decoder'] = await prop('hwdec-current');
      r['audio'] = await prop('audio-codec-name');
      r['channels'] = (await num_('audio-params/channel-count')).round();
      r['out'] = '${await prop('current-ao')} ${await prop('audio-out-params/channel-count')}ch ${await prop('audio-out-params/samplerate')}';
      r['dropped'] = (await num_('frame-drop-count') + await num_('decoder-frame-drop-count')).round();
      need((moved - secs).abs() < .8, 'time moved $moved in $secs s');
      need(((r['decoded_fps'] as double) - 25).abs() < 2 && r['dropped'] as int < 12, 'frames missing');
      need((sound - secs).abs() < .8, 'sound moved $sound in $secs s');
      need(r['video'] == c.video && player.state.width == c.width, 'wrong picture');
      need((r['audio'] as String).startsWith(c.audio) && r['channels'] == c.channels, 'wrong sound');
      need(r['decoder'] != '', 'no picture decoder');
      final s1 = await seen(), t1 = await num_('time-pos');
      r['picture_says'] = s1;
      r['player_says'] = double.parse(t1.toStringAsFixed(2));
      need(s1 != null && (c.live || (s1 - t1).abs() < 1.6), 'picture does not match the time');
      if (s1 == null && lastFrame.isNotEmpty) await post('/frame', lastFrame);          // keep a picture that could not be read, to look at it
      if (c.name.contains('4K')) {
        await post('/note', 'SHOT');
        await Future<void>.delayed(const Duration(milliseconds: 1800));
      }
      if (c.seek case final to?) {
        final w = Stopwatch()..start();
        await player.seek(Duration(milliseconds: (to * 1000).round()));
        final ok = await until(() async => await prop('seeking') == 'no' && (await num_('time-pos') - to).abs() < 1 && await prop('core-idle') == 'no', ms: 8000);
        r['seek_ms'] = ok == null ? null : w.elapsedMilliseconds;
        r['seek_picture'] = await seen();
        r['seek_time'] = double.parse((await num_('time-pos')).toStringAsFixed(2));
        need(ok != null && r['seek_picture'] != null && ((r['seek_picture'] as int) - (r['seek_time'] as double)).abs() < 1.6, 'seek landed wrong');
      }
      need(errors.isEmpty, 'player reported an error');
      final s = await get('/stats');
      r['most_connections'] = s['max'];
      r['memory_mb'] = ProcessInfo.currentRss >> 20;
      r['to'] = (await get('/time'))['t'];
    } catch (e) {
      fail.add('$e');
    }
    done(r, fail);
  }

  void done(Map<String, Object?> r, List<String> fail) {
    r['fail'] = fail;
    r['errors'] = errors.toSet().take(4).toList();
    if (fail.isNotEmpty) r['warnings'] = warnings.toSet().take(12).toList();
    results.add(r);
    unawaited(post('/note', '${fail.isEmpty ? 'PASS' : 'FAIL'} ${jsonEncode(r)}'));
  }

  Future<void> tracks() async {
    await say('Two languages, two subtitles');
    final fail = <String>[];
    final r = <String, Object?>{'name': 'MKV, 2 audio + SRT + ASS'};
    void need(bool ok, String what) => ok ? null : fail.add(what);
    var text = '';
    final sub = player.stream.subtitle.listen((s) => text = s.join(' ').trim());
    try {
      r.addAll(await open('/media/tracks.mkv'));
      await until(() async => player.state.tracks.subtitle.length >= 4 && player.state.tracks.audio.length >= 4, ms: 5000);
      final au = player.state.tracks.audio.where((t) => int.tryParse(t.id) != null).toList(), su = player.state.tracks.subtitle.where((t) => int.tryParse(t.id) != null).toList();
      r['tracks'] = [for (final t in au) 'audio ${t.language} ${t.codec}', for (final t in su) 'sub ${t.language} ${t.codec}'];
      need(au.length == 2 && su.length == 2 && au[1].language == 'fra' && su[1].language == 'fra', 'wrong track list');
      final w = Stopwatch()..start();
      await player.setAudioTrack(au[1]);
      final x = await until(() async => await prop('audio-codec-name') == 'ac3' && await prop('current-tracks/audio/lang') == 'fra' && await num_('audio-pts') > 0, ms: 5000);
      r['audio_switch_ms'] = x == null ? null : w.elapsedMilliseconds;
      need(x != null, 'audio did not switch');
      for (final (i, word) in [(0, 'SRT line'), (1, 'ASS line')]) {
        text = '';
        await player.setSubtitleTrack(su[i]);
        final y = await until(() async => text.contains(word), ms: 4000);
        final n = int.tryParse(text.split(' ').last), t = await num_('time-pos');
        r['${word.substring(0, 3)}_ms'] = y;
        r['${word.substring(0, 3)}_text'] = '$text at ${t.toStringAsFixed(1)}';
        need(y != null && n != null && (n - t).abs() < 1.6, '$word not shown at the right time');
      }
      await post('/note', 'SHOT');                         // the runner photographs the screen: picture, counter, subtitle
      await Future<void>.delayed(const Duration(milliseconds: 1800));
      await player.setSubtitleTrack(SubtitleTrack.no());
      need(await until(() async => await prop('sid') == 'no', ms: 2000) != null, 'subtitles did not go off');
      need(errors.isEmpty, 'player reported an error');
      r['to'] = (await get('/time'))['t'];
    } catch (e) {
      fail.add('$e');
    }
    await sub.cancel();
    done(r, fail);
  }

  /// A live channel that hangs up (or goes silent). [app]: a watchdog in the app opens it again; otherwise mpv's own option does.
  Future<void> reconnect(String name, String path, {required bool app}) async {
    await say(name);
    final fail = <String>[];
    final r = <String, Object?>{'name': name};
    try {
      final native = player.platform as NativePlayer;
      await native.setProperty('stream-lavf-o', app ? '' : 'reconnect=1,reconnect_at_eof=1,reconnect_streamed=1,reconnect_delay_max=2');
      r.addAll(await open(path));
      var last = -1.0, still = Stopwatch()..start(), opened = 0, longest = 0;
      final all = Stopwatch()..start();
      while (all.elapsedMilliseconds < 20000) {
        final t = await num_('time-pos');
        if (t != last && await prop('core-idle') == 'no') {
          if (still.elapsedMilliseconds > longest) longest = still.elapsedMilliseconds;
          last = t;
          still = Stopwatch()..start();
        }
        if (still.elapsedMilliseconds > longest) longest = still.elapsedMilliseconds;
        if (app && (player.state.completed && still.elapsedMilliseconds > 200 || still.elapsedMilliseconds > 4000)) {
          opened++;
          await player.stop();                               // let go first: a service with one connection counts the dead one too
          await until(() async => await prop('idle-active') == 'yes', ms: 3000);
          await player.open(Media('$server$path'));
          still = Stopwatch()..start();
          await until(moving, ms: 6000);
          if (still.elapsedMilliseconds > longest) longest = still.elapsedMilliseconds;
        }
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      final s = await get('/stats');
      r['connections_made'] = s['total'];
      r['most_connections'] = s['max'];
      r['longest_stop_ms'] = longest;
      if (app) r['reopened'] = opened;
      if ((s['total'] as int) < 2) fail.add('never came back');
      if (longest > 6500) fail.add('stood still for $longest ms');
      if (still.elapsedMilliseconds > 3000) fail.add('stopped at the end');
      if (s['max'] != 1) fail.add('used ${s['max']} connections at once');
      await native.setProperty('stream-lavf-o', '');
    } catch (e) {
      fail.add('$e');
    }
    done(r, fail);
  }

  /// Many services allow one connection: changing channel must close the old one first, and stop must let go.
  Future<void> oneConnection() async {
    await say('One connection only');
    final fail = <String>[];
    final r = <String, Object?>{'name': 'one connection when zapping'};
    try {
      r.addAll(await open('/live/aac.ts'));
      final zaps = <int?>[];
      for (final p in ['/live/mp2.ts', '/live/aac.ts', '/live/mp2.ts', '/live/aac.ts']) {
        await Future<void>.delayed(const Duration(milliseconds: 1200));
        final before = (await get('/stats'))['total'] as int, w = Stopwatch()..start();
        await player.open(Media('$server$p'));
        await until(() async => (await get('/stats'))['total'] as int > before && await moving() && await num_('time-pos') > 0, ms: 8000);
        zaps.add(w.elapsedMilliseconds);
      }
      r['zap_ms'] = zaps;
      r['most_connections'] = (await get('/stats'))['max'];
      final w = Stopwatch()..start();
      await player.stop();
      final gone = await until(() async => (await get('/stats'))['open'] == 0, ms: 5000);
      r['stop_lets_go_ms'] = gone == null ? null : w.elapsedMilliseconds;
      if (r['most_connections'] != 1) fail.add('used ${r['most_connections']} connections at once');
      if (gone == null) fail.add('stop kept the connection');
    } catch (e) {
      fail.add('$e');
    }
    done(r, fail);
  }

  /// HLS normally opens the next piece while the last is still coming; a service with one connection may refuse that.
  Future<void> oneAtATimeHls() async {
    final native = player.platform as NativePlayer;
    const was = 'seg_max_retry=5,strict=experimental,allowed_extensions=ALL,protocol_whitelist=[udp,rtp,tcp,tls,data,file,http,https,crypto]';
    await native.setProperty('demuxer-lavf-o', '$was,http_multiple=0');
    await check(const Case('HLS live, one request at a time', '/live/hls.m3u8', 'aac', live: true, seek: null));
    if (results.last['most_connections'] != 1) (results.last['fail'] as List).add('used more than one connection');
    await native.setProperty('demuxer-lavf-o', was);
  }

  Future<void> run() async {
    if (!kIsWeb && Platform.isAndroid) await Future<void>.delayed(const Duration(seconds: 1));
    await until(() async { try { return (await get('/time')).isNotEmpty; } catch (_) { return false; } }, ms: 30000);
    config = await get('/config');                          // {"only": "HEVC", "vo": .., "hwdec": .., "libass": true, "set": {"ao": "audiotrack"}} to try things out
    player.stream.error.listen(errors.add);
    player.stream.log.listen((l) => warnings.add('${l.prefix}: ${l.text.trim()}'));
    setState(() => ready = true);
    only = config['only'] as String? ?? '';
    for (final MapEntry(:key, :value) in ((config['set'] as Map?) ?? {}).entries) {
      await (player.platform as NativePlayer).setProperty('$key', '$value');
    }
    Object? control;
    if (Platform.isAndroid) {
      try {
        control = await const MethodChannel('control').invokeMethod<String>('play', '$server/media/mp4.mp4');
      } catch (e) {
        control = '$e';
      }
      await post('/note', "Without media_kit, after 5 s: $control");
    }
    final info = {'set': config, 'without_media_kit_after_5s': control, 'mpv': await prop('mpv-version'), 'ffmpeg': await prop('ffmpeg-version'), 'config': await prop('mpv-configuration')};
    for (final c in cases) {
      if (c.name.contains(only)) await check(c);
    }
    if (only.isEmpty || only == 'tracks') await tracks();
    if (only.isEmpty) {
      await oneAtATimeHls();
      await reconnect('live hangs up: app opens it again', '/live/drop.ts', app: true);
      await reconnect('live goes silent: app opens it again', '/live/stall.ts', app: true);
      await reconnect('live hangs up: mpv option', '/live/drop.ts', app: false);
      await oneConnection();
    }
    await player.stop();
    await post('/results', {'platform': Platform.operatingSystem, 'os': Platform.operatingSystemVersion, 'mode': kReleaseMode ? 'release' : 'debug', 'player': info, 'results': results});
    exit(0);
  }

  @override
  Widget build(BuildContext context) => Directionality(
        textDirection: TextDirection.ltr,
        child: Stack(children: [
          if (ready) Positioned.fill(child: RepaintBoundary(key: screen, child: Video(controller: video, controls: NoVideoControls))),
          Positioned(left: 24, bottom: 24, child: Text(status, style: const TextStyle(fontSize: 22, color: Color(0xffffffff)))),
        ]),
      );
}
