import 'dart:async';

import 'package:flutter/widgets.dart';

import 'depth.dart';
import 'discover.dart';
import 'loads.dart';
import 'source.dart';
export 'depth.dart';
export 'discover.dart';
export 'loads.dart';
export 'source.dart';

/// What the screens see. Behind [Library] stands the Rust core ([Real], lib/real.dart), or sample titles ([Demo], lib/demo.dart).
enum Kind { movie, show }

enum Health { good, wait, bad, unknown }

class Item {
  const Item({required this.id, required this.kind, required this.name, required this.poster, this.wide = '', this.year, this.genre = '', this.rating, this.minutes, this.plot = '', this.cast = const [], this.seasons = 0, this.versions = const [], this.quality = '', this.languages = '', this.times = ''});

  /// Where the service says the intro and the credits are, for lib/skip.dart.
  final String times;
  final String id, name, poster, wide, genre, plot;

  /// What its versions offer, in a few letters: "4K", "EN  FR".
  final String quality, languages;
  final Kind kind;
  final int? year, minutes;
  final double? rating;
  final int seasons;
  final List<String> cast;
  final List<Version> versions;

  /// "1926, comedy, rated 8.1, 1 h 35 min"
  String facts({bool rated = true}) => [
    if (year != null) '$year', if (genre.isNotEmpty) genre, if (rated && rating != null) 'rated $rating', if (seasons > 0) '$seasons season${seasons == 1 ? '' : 's'}', if (minutes != null) spell(minutes!),
  ].join(', ');
}

/// The same film in another language or quality: one title, several of these.
class Version {
  const Version(this.id, this.name, {this.edition = ''});
  final String id, name;

  /// The name of its edition as [name] says it, or ''.
  final String edition;
}

class Episode {
  const Episode({required this.id, required this.season, required this.number, required this.name, required this.picture, this.date, this.minutes, this.part = 0, this.plot = '', this.rating, this.times = '', this.marks = const []});
  final String id, name, picture, plot;

  /// Those the service knows itself.
  final List<Mark> marks;
  final double? rating;

  /// Where the service says the intro and the credits are, for lib/skip.dart.
  final String times;
  final int season, number;
  final DateTime? date;
  final int? minutes;
  final double part;
}

class Channel {
  const Channel({required this.id, required this.name, this.number = 0, this.logo = '', this.picture = '', this.color = 0xFF3B4F8F, this.group = '', this.replayDays = 0, this.region = ''});
  final String id, name, logo, picture, group;

  /// Its language or region, such as 'French'; '' when nobody knows.
  final String region;
  final int number, color, replayDays;
}

/// A language or region that channels are in.
class Region {
  const Region(this.name, this.count);
  final String name;
  final int count;
}

class Programme {
  const Programme(this.name, this.start, this.end, [this.plot = '']);
  final String name, plot;
  final DateTime start, end;
  double part(DateTime now) => (now.difference(start).inSeconds / end.difference(start).inSeconds).clamp(0, 1).toDouble();
  bool on(DateTime now) => !now.isBefore(start) && now.isBefore(end);
}

class Resume {
  const Resume(this.item, this.part, this.note, [this.episode, this.left = 0]);

  /// Minutes.
  final int left;
  final Item item;
  final double part;
  final String note;
  final Episode? episode;
}

class Address {
  const Address(this.url, this.health, [this.ms]);
  final String url;
  final Health health;
  final int? ms;
}

class Service {
  const Service({required this.id, required this.name, this.on = true, this.addresses = const [], this.channels = 0, this.movies = 0, this.shows = 0, this.updated, this.kind = 'xtream', this.about = ''});

  /// "xtream", "m3u", or that of a [Source]; and in a few words whose or where it is: "ada", "/films".
  final String kind, about;
  final int id;
  final String name;
  final bool on;
  final List<Address> addresses;
  final int channels, movies, shows;
  final DateTime? updated;
}

/// One line of what is happening while signing in or updating: done, or how far.
class Step {
  const Step(this.name, {this.done = false, this.failed = false, this.note = ''});
  final String name, note;
  final bool done, failed;
}

class SignIn {
  const SignIn.xtream(this.addresses, this.user, this.password) : playlist = '', other = null;
  const SignIn.playlist(this.playlist) : addresses = const [], user = '', password = '', other = null;

  /// A media server, a folder, a playlist file or links.
  const SignIn.other(Source this.other) : addresses = const [], user = '', password = '', playlist = '';
  final Source? other;
  final List<String> addresses;
  final String user, password, playlist;
}

class Fresh {
  const Fresh(this.version, this.news, {this.bytes = 0, this.store = false});
  final String version;
  final List<String> news;
  final int bytes;

  /// The copy came from a store, so the button opens the store or its own updater.
  final bool store;
}

/// Everything found for a few letters: exact names first, one line for each title.
class Found {
  const Found(this.movies, this.shows, this.channels);
  final List<Item> movies, shows;
  final List<Channel> channels;
  bool get nothing => movies.isEmpty && shows.isEmpty && channels.isEmpty;
}

/// A programme that was found by its title, and where it is on.
class Airing {
  const Airing(this.channel, this.programme);
  final Channel channel;
  final Programme programme;
}

/// What to give the player.
class Playing {
  const Playing(this.url, {required this.title, this.note = '', this.live = false, this.from = Duration.zero, this.item, this.episode, this.channel, this.version, this.headers = const {}, this.more, this.gain = 0});
  final String url, title, note;

  /// Decibels louder than it comes, as somebody said of this channel.
  final int gain;

  /// Subtitles beside it, chapters, and whom to tell.
  final Extras? more;
  final Version? version;

  /// What the server wants to be told, when the list says so.
  final Map<String, String> headers;
  final bool live;
  final Duration from;
  final Item? item;
  final Episode? episode;
  final Channel? channel;
}

/// Somebody who watches here (lib/people.dart). [face] and [color] are names in design/brand/faces.json; one that is missing or unknown is the entry at the id modulo the length.
/// A new one has the [id] '' until [Library.savePerson] gives it one, and with no [color] the first that nobody has.
class Person {
  const Person({this.id = '', required this.name, this.face = '', this.color = '', this.kids = false, this.admin = false});
  final String id, name, face, color;

  /// Exactly one is. It is given on with [Library.handOver] only; [Library.savePerson] does not look at it.
  final bool kids, admin;
  Person but({String? name, String? face, String? color, bool? kids}) => Person(id: id, name: name ?? this.name, face: face ?? this.face, color: color ?? this.color, kids: kids ?? this.kids, admin: admin);
}

/// The names of the colours a person can have, in their order; lib/faces.dart sets them when it has read the file.
List<String> personColors = const [];

abstract class Library extends ChangeNotifier {
  DateTime get now => DateTime.now();
  List<Service> get services;
  List<Item> get featured;
  List<Resume> get resume;
  List<Channel> get onNow;

  List<String> groups(String section); // 'live', 'movies' or 'shows'
  Future<List<Item>> items(Kind kind, {String? group, int from = 0, int count = 60});
  Future<Item> item(String id);
  Future<List<Item>> similar(Item item);
  Future<List<Episode>> episodes(Item show, int season);
  Future<List<Channel>> channels({String? group});
  Future<List<Programme>> guide(Channel channel);
  Future<Found> find(String text);

  /// What the channels show with these words in the title, now and in the next days, the soonest first. A new search ends the one before; an empty one only does that.
  Future<List<Airing>> programmes(String text) async => const [];

  /// Channels by name, with 2 before 11, or as the service numbers them.
  bool get byName => choice('chorder', 'name') == 'name';
  set byName(bool on) => choose('chorder', on ? 'name' : 'number');

  // ---- languages or regions of the channels (live agent; the chips are RegionChips in lib/screens/regions.dart)

  /// The person's own languages first, then the largest; empty when there are not at least two.
  List<Region> get regions => const [];

  /// The chosen one, '' for all. Remembered for each person, and the same in Live and on Home.
  String get region => '';
  set region(String name) {}

  /// Those of [channels] that are in the chosen region.
  List<Channel> within(List<Channel> channels) { final r = region; return r.isEmpty ? channels : [for (final c in channels) if (c.region == r) c]; }

  bool saved(String id);
  void save(String id, bool on);
  List<Item> get list;
  void forget(Resume r);
  void clearHistory();

  /// A choice that is remembered, such as the size of subtitles.
  String choice(String key, String standard);
  void choose(String key, String value);

  Future<Playing> open({Item? item, Episode? episode, Channel? channel, Version? version, bool fromStart = false});
  void watched(Playing s, Duration at, Duration length);

  /// The same film from the same place in at most so many bits a second; 0 for the film as it is. Only where [Extras.makes] says so.
  Future<Playing> inSize(Playing s, int bits) async => s;

  /// Something that comes with a title: a trailer, how it was made. Its place is not remembered.
  Future<Playing> playExtra(Item item, Extra extra) async => throw StateError('This is no longer there.');

  /// What a film belongs to, with at least one other that is here, in the order of the story.
  Future<List<Together>> sets(Item item) async => const [];

  /// How many screens the service of what plays counts now, and how many it allows; null when it does not say. For the player.
  Future<({int used, int of})?> counted(Playing s) async => null;

  void use(int service, bool on);
  void remove(int service);

  /// The steps as they stand, sent again each time one changes. Cancel the subscription to stop.
  /// With [service] it changes the login of one that is there.
  Stream<List<Step>> signIn(SignIn login, {int? service});

  /// What a login has now, to change it.
  SignIn? login(int service);
  Future<List<Address>> addresses(int service);
  Stream<List<Step>> update(int service);

  /// Films taken along on this device.
  Downs get downs => Downs.none;

  // ---- other sources than TV services (sources agent; lib/source.dart, lib/screens/add.dart)
  MediaDoor door() => throw UnsupportedError('no media servers');

  /// The name of LectusPlay Home when this device has joined it, else ''. Its films can be a service.
  String get homeName => '';

  /// Films and channels added by their address.
  List<Link> get links => const [];

  /// Keeps one more in the service "Links", or takes it out.
  Future<void> keepLink(Link link, {bool on = true}) async {}

  /// A kept one is a title like any other, so it goes on where it was left.
  Future<Playing> openLink(Link link) async => Playing(link.url, title: link.name, live: link.live);

  // ---- outside knowledge (settings agent; classes in lib/discover.dart, widgets in lib/screens/marks.dart)

  /// Rows for 'home', 'movies' or 'shows', the best first, only of titles that can be played. They are there at once: made when an update ends, kept in a file. "For you" is one of them. Rows with a r.group ("Horror") go before the newest of the same kind.
  /// The library tells its listeners when they change. Draw each as a Rail of posters: `for (final r in lib.suggestions('movies')) Rail(r.title, ...)`; r.note goes beside the title, r.notes[item.id] under a poster.
  List<Suggested> suggestions(String section) => const [];

  /// The marks of a title that was looked at before; never asks anybody. `Marks(item)` draws them with logos and looks for them when a title's page opens.
  List<Mark> marks(Item item) => const [];

  /// Marks, reviews, trailer, cast and a wide picture. Asks the first time, then for two weeks from a file. On a title's page: `Marks(item)` for the logos,
  /// which lead to the reviews when they are pressed, and `reviews(item).then((t) => t.wide)` for the big picture when the service has none.
  Future<Told> reviews(Item item) async => const Told();

  // ---- in depth (lib/depth.dart). What a stream says first is what the service knows, the rest comes when others have answered.

  Stream<TitleFacts> facts(Item item) => const Stream.empty();

  /// All seasons, with the mark each episode has at one place.
  Stream<List<SeasonFacts>> seasons(Item show) => const Stream.empty();
  Stream<SeasonFacts> season(Item show, int number) => const Stream.empty();
  Stream<EpisodeFacts> episodeFacts(Item show, Episode e) => const Stream.empty();

  /// Somebody in [item].
  Stream<Somebody> somebody(Role r, Item item) => const Stream.empty();

  // ---- Home (settings agent). All of it is there at once: made once a day after an update, kept in a file. Empty when nothing is known, so the row is left out.

  /// Up to eight new titles for the big picture.
  List<Latest> get latest => const [];

  /// The ten of this week.
  List<Item> get top => const [];

  /// Soon in cinemas, the soonest first; needs the person's key of TMDB.
  List<Coming> get soon => const [];

  /// The bell of one of [soon]. It belongs to [me] and stays after the film left the list.
  void tellMe(Coming film, bool on) {}

  /// Films with a bell that came into the lists: a small note on Home until [arrivalSeen]. They also stand first among "New movies" of `suggestions('home')` for two weeks.
  List<Item> get arrivals => const [];
  void arrivalSeen(Item item) {}

  /// Films on channels from 18:00 to 02:00, the soonest first.
  List<Tonight> get tonight => const [];
  List<Item> get awards => const [];

  /// Under 90 minutes and well rated.
  List<Item> get short => const [];

  // ---- people and PIN (settings agent; lib/people.dart). Each has their own list, history, favourites and searches: list, resume, saved, watched and so on are always those of [me].

  /// Never empty, at most six. The first one is '0', called "Me" until somebody changes it.
  List<Person> get people => const [Person(id: '0', name: 'Me', admin: true)];
  Person get me => people.first;

  /// Closes adult titles too. Ask for the PIN first when [me] is a Kids profile and there is one: `if (lib.me.kids && lib.hasPin) ...`.
  void become(String id) {}

  /// Adds one (id '') or changes one, and gives it back as it is kept; null when there are six already.
  Person? savePerson(Person p) => null;

  /// With everything that was theirs. The admin stays.
  void removePerson(String id) {}

  /// Makes somebody else the admin.
  void handOver(String id) {}

  /// Whether [me] may change more in Settings than their own look, subtitles, name and picture. The limits (docs/home.md, "Admin") decide it for the others.
  bool get maySet => me.admin || !me.kids; // lib/limits.dart

  /// Everybody can have a PIN of their own, to come in: ask for it before [become] when `pinOf(id)`, with `PinPage(check: (d) => lib.pinIs(id, d))`. The admin's opens what is the admin's, see below.
  bool pinOf(String who) => false;
  bool pinIs(String who, String digits) => false;
  void setPinOf(String who, String? digits) {}

  /// The admin's PIN. It guards adult titles, leaving a Kids profile, and what only the admin may do. `askPin(context)` and `makePin(context)` in lib/screens/pin.dart (start agent, it is there) draw the page for it.
  bool get hasPin => false;

  /// True once the PIN was typed; until somebody else watches, or the app closes.
  bool get unlocked => false;
  bool unlock(String digits) => false;
  void setPin(String? digits) {}

  /// The last things searched for, the newest first.
  List<String> get searches => const [];
  void searched(String text) {}
  void forgetSearches() {}

  Fresh? get fresh;
  Future<void> install(void Function(double part) progress);
  void later();
}

/// Gives the library to every screen below it: `final lib = LibraryOf.of(context);`
class LibraryOf extends InheritedNotifier<Library> {
  const LibraryOf({super.key, required Library super.notifier, required super.child});
  static Library of(BuildContext context) => context.dependOnInheritedWidgetOfExactType<LibraryOf>()!.notifier!;

  /// For a button: reads it once, without building again when it changes.
  static Library read(BuildContext context) => context.getInheritedWidgetOfExactType<LibraryOf>()!.notifier!;
}

String spell(int minutes) => minutes < 60 ? '$minutes min' : '${minutes ~/ 60} h${minutes % 60 == 0 ? '' : ' ${minutes % 60} min'}';
String clock(DateTime t) => '${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')}';
String day(DateTime t) => '${t.day} ${const ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][t.month - 1]} ${t.year}';
String span(Duration d) => d.inHours > 0 ? '${d.inHours}:${(d.inMinutes % 60).toString().padLeft(2, '0')}:${(d.inSeconds % 60).toString().padLeft(2, '0')}' : '${d.inMinutes}:${(d.inSeconds % 60).toString().padLeft(2, '0')}';
