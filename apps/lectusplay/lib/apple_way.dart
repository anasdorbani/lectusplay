import 'data.dart';
import 'engine.dart' show Way;
import 'home_sync.dart' show Homes;
import 'thing.dart';

/// How Apple's player gets a title: it knows HLS, MP4 and MOV, and an Apple TV sends no headers of ours. What is something else is made ready by LectusPlay Home or by the media server it comes from.
Future<Way> appleWay(Library lib, Playing p, {Homes? home}) async {
  Way way(String url) => (url: url, headers: const {});
  final u = Uri.tryParse(p.url), path = (u?.path ?? p.url).toLowerCase();
  if (p.headers.isEmpty && _ready.hasMatch(path)) return way(p.url);
  Object? wrong;
  final thing = Thing.playing(lib, p)?.onScreen(lib);
  if (home != null && thing != null) {
    try {
      final a = await home.request('POST', '/v1/tickets', {'who': lib.me.id, 'items': [thing], 'profile': profile, 'mimes': const ['video/mp4', 'application/x-mpegurl'], 'words': '', 'stream': false});
      if (a case {'items': [{'url': final String url}, ...]}) return way(url);
    } catch (e) { wrong = e; }
  }
  if (_served(u, p.headers) case final to?) return way(to);
  // The channels of a TV service come as HLS too, when the ending asks for it.
  if (p.live && u != null) {
    if (RegExp(r'^/(?:live/)?([^/]+/[^/]+/\d+)(?:\.ts)?$').firstMatch(u.path) case final m?) return way(u.replace(path: '/live/${m[1]}.m3u8').toString());
  }
  if (_ready.hasMatch(path)) return (url: p.url, headers: p.headers);
  throw wrong ?? 'This file plays only here. With LectusPlay Home on a computer at home it also goes over AirPlay.';
}

final _ready = RegExp(r'\.(m3u8|mp4|m4v|mov)$');

/// A film of Jellyfin, Emby or Home, made ready there. The sign-in goes into the address, because an Apple TV asks by itself.
String? _served(Uri? u, Map<String, String> headers) {
  final m = RegExp(r'^(.*/Videos/[^/]+)/stream', caseSensitive: false).firstMatch(u?.path ?? '');
  if (u == null || m == null) return null;
  final q = {for (final MapEntry(:key, :value) in u.queryParameters.entries) key.toLowerCase(): value};
  final token = q['apikey'] ?? q['api_key'] ?? headers.entries.map((h) => switch (h.key.toLowerCase()) { 'x-emby-token' || 'x-mediabrowser-token' => h.value, 'authorization' || 'x-emby-authorization' => RegExp('Token="([^"]+)"').firstMatch(h.value)?[1], _ => null }).nonNulls.firstOrNull;
  final source = q['mediasourceid'], play = q['playsessionid'];
  if (token == null || source == null) return null;
  return u.replace(path: '${m[1]}/master.m3u8', queryParameters: {'MediaSourceId': source, 'DeviceId': q['deviceid'] ?? 'apple', 'PlaySessionId': ?play, 'ApiKey': token, 'api_key': token,
    'VideoCodec': 'h264', 'AudioCodec': 'aac,ac3', 'TranscodingMaxAudioChannels': '6', 'VideoBitrate': '20000000', 'AudioBitrate': '384000', 'SegmentContainer': 'ts', 'MinSegments': '1', 'BreakOnNonKeyFrames': 'true'}).toString();
}

/// What Apple's player shows by itself.
const profile = {
  'DirectPlayProfiles': [{'Type': 'Video', 'Container': 'mp4,m4v,mov', 'VideoCodec': 'h264,hevc', 'AudioCodec': 'aac,ac3,eac3,alac,mp3'}],
  'TranscodingProfiles': [{'Type': 'Video', 'Container': 'mp4', 'Protocol': 'hls', 'VideoCodec': 'hevc,h264', 'AudioCodec': 'aac,ac3,eac3'}],
};
