import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import 'data.dart';
import 'kept_music.dart';

/// Films and episodes that are taken along (apps/core/src/loads.rs). This is what the screens see: [Downs] itself offers nothing, as in a browser,
/// lib/real_loads.dart stands over the core, and lib/demo_loads.dart has samples.
enum DownState { waits, made, coming, here, failed }

/// One film or episode that somebody wants here.
class Down {
  const Down({required this.id, required this.item, this.key = '', this.episode, this.state = DownState.waits, this.size = 1, this.part = 0, this.bytes = 0, this.left = -1, this.waits = '', this.words = '', this.byItself = false, this.picture = ''});
  final String id;
  final Item item;

  /// Which version of [item] it is.
  final String key;
  final Episode? episode;
  final DownState state;

  /// 0 best, 1 good, 2 small.
  final int size, bytes;

  /// Seconds, -1 when nobody can say.
  final int left;
  final double part;

  /// Why it waits, in the core's short word, and what a server said about it.
  final String waits, words;

  /// The next of a show, which nobody asked for by hand.
  final bool byItself;

  /// Its poster or still as a file here, or ''.
  final String picture;
  bool get here => state == DownState.here;
  bool get moves => state == DownState.coming || state == DownState.made;
}

/// Of a show the next few come by themselves.
class DownNext {
  const DownNext(this.item, this.next, {this.seenGo = true});
  final Item item;
  final int next;
  final bool seenGo;
}

/// How large it would be: 0 best, 1 good, 2 small; 0 bytes when nobody knows. [same] is the file as it is at home.
class DownOffer {
  const DownOffer(this.size, this.bytes, {this.same = false});
  final int size, bytes;
  final bool same;
}

class DownRules {
  const DownRules({this.wifiOnly = true, this.most = 0, this.size = 1, this.seenGo = true, this.days = 0});
  final bool wifiOnly, seenGo;

  /// GB in all, 0 for as many as there is room; days until a film goes, 0 for never.
  final int most, size, days;
  DownRules but({bool? wifiOnly, int? most, int? size, bool? seenGo, int? days}) => DownRules(wifiOnly: wifiOnly ?? this.wifiOnly, most: most ?? this.most, size: size ?? this.size, seenGo: seenGo ?? this.seenGo, days: days ?? this.days);
}

class DownRoom {
  const DownRoom({this.used = 0, this.free = -1, this.place = '', this.there = true, this.moving = false});

  /// Bytes; [free] is -1 when nobody knows.
  final int used, free;
  final String place;

  /// False when the card is not in, and true while films go to another place.
  final bool there, moving;
}

class Downs extends ChangeNotifier {
  static final none = Downs();

  /// Whether this device can keep films at all.
  bool get there => false;

  /// Whether [item] may be kept. A copy from a store keeps only what comes from one's own servers: the stores refuse apps that save what a TV service or a playlist streams.
  bool may(Item item) => there;
  static bool ownServer(String kind) => const {'home', 'folder', 'jellyfin', 'emby', 'plex'}.contains(kind);

  /// No connection, or Home is not to be reached and there is no other service: only what is here plays.
  bool get alone => false;

  /// What [Library.me] wants here, and may see.
  List<Down> get list => const [];
  List<DownNext> get nexts => const [];
  DownRules get rules => const DownRules();
  DownRoom get room => const DownRoom();

  /// The size was chosen once.
  bool get asked => false;

  /// Songs, which have pages of their own.
  KeptMusic get songs => KeptMusic.none;

  Future<List<DownOffer>> sizes(Item item, {Episode? episode, Version? version}) async => const [];

  /// With a [size] that one is used from now on.
  Future<void> take(Item item, {List<Episode> episodes = const [], Version? version, int? size}) async {}

  /// False while it plays.
  Future<bool> away(Down d) async => false;
  Future<void> first(Down d) async {}
  Future<void> again() async {}

  /// 0 for no more; [from] is where it begins when nothing of the show was seen.
  Future<void> keep(Item show, int next, {bool seenGo = true, Episode? from, Version? version}) async {}
  void set(DownRules r) {}

  /// Other places on this device, such as a card: their names and folders. With [folders] any can be chosen.
  Future<List<(String, String)>> places() async => const [];
  bool get folders => false;

  /// Why not, in words, or null.
  Future<String?> move(String place) async => null;

  // ---- worked out from the above

  Down? of(Item item, [Episode? e]) => list.where((d) => _is(d, item) && (e == null ? d.episode == null : d.episode?.season == e.season && d.episode?.number == e.number)).firstOrNull;
  List<Down> ofShow(Item show, [int? season]) => [for (final d in list) if (d.episode != null && _is(d, show) && (season == null || d.episode!.season == season)) d]..sort((a, b) => a.episode!.season != b.episode!.season ? a.episode!.season - b.episode!.season : a.episode!.number - b.episode!.number);
  DownNext? next(Item show) => nexts.where((n) => n.item.id == show.id).firstOrNull;
  static bool _is(Down d, Item i) => d.item.id == i.id || i.versions.any((v) => v.id.isNotEmpty && v.id == d.key);
}

/// "phone", "tablet" or "computer", for "On this phone".
String thisDevice(BuildContext context) => defaultTargetPlatform != TargetPlatform.iOS && defaultTargetPlatform != TargetPlatform.android ? 'computer' : MediaQuery.sizeOf(context).shortestSide < 600 ? 'phone' : 'tablet';

/// "710 MB", "3.8 GB", "14 GB"
String gigs(int bytes) {
  if (bytes < 999500000) return '${(bytes / 1e6).ceil()} MB';
  final g = bytes / 1e9;
  return g < 9.95 ? '${g.toStringAsFixed(1).replaceFirst('.0', '')} GB' : '${g.round()} GB';
}

/// Why something waits, in simple words.
String whyWaits(Down d, String device) => waitsFor(d.waits, d.words, device);
String waitsFor(String why, String words, String device) => switch (why) {
  'wifi' => 'Starts with Wi-Fi', 'net' => 'Starts with a connection', 'away' => 'Starts at home', 'row' => 'Next in line', 'busy' => 'Starts when nobody watches', 'home busy' => 'Home is busy, it comes after',
  'limit' => 'Your limit is reached', 'full' => 'No room left on this $device', 'place' => 'The card is not there', 'home full' => 'Home has no room for it', 'ffmpeg' => 'Home cannot make it smaller',
  'login' => words.isEmpty ? 'Your service wants a new sign in' : words, 'server' => 'No answer, tries again soon', _ => 'Starts soon',
};

/// The second line of a row: how far it is, how large, or why it waits.
String howFar(Down d, String device) => switch (d.state) {
  DownState.here => d.waits == 'place' ? 'The card is not there' : gigs(d.bytes),
  DownState.made => d.part > 0 ? 'Home makes it smaller, ${percent(d.part)}' : 'Home makes it smaller',
  DownState.coming => [percent(d.part), if (d.left >= 0) d.left < 60 ? 'under a minute left' : '${spell((d.left / 60).ceil())} left'].join(', '),
  DownState.waits => whyWaits(d, device),
  DownState.failed => d.words.isEmpty ? 'It did not work' : d.words,
};

/// Never "100 %" before it is there.
String percent(double part) => '${(part.clamp(0, 1) * 100).floor().clamp(0, 99)} %';
