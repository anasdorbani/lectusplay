import 'dart:math';

import 'data.dart';

/// Everything about a title, a season, an episode or a person that is more than a list has. Whatever nobody knows is empty, and the screens leave it out.

/// Somebody in a title. [id] is their number at the service, or ''; [job] is "actor", "director", "writer", "producer", "composer" or "creator".
class Role {
  const Role(this.name, {this.id = '', this.part = '', this.job = 'actor', this.picture = ''});
  final String id, name, part, job, picture;
  bool get plays => job == 'actor';
}

/// One that was won, or for which somebody was only named. [of] is who got it, on a person's page what for.
class Award {
  const Award(this.name, {this.year = 0, this.won = true, this.of = ''});
  final String name, of;
  final int year;
  final bool won;
}

class NextEpisode {
  const NextEpisode(this.season, this.number, this.date, [this.name = '']);

  /// [number] is 0 for a special.
  final int season, number;
  final DateTime date;
  final String name;
}

/// Something that comes with a title. A trailer that is only a page somewhere has a [url] and no [id].
class Extra {
  const Extra(this.name, {this.id = '', this.kind = 'extra', this.seconds = 0, this.picture = '', this.url = ''});
  final String id, name, picture, url;

  /// "trailer", "behind", "scene", "deleted", "interview", "short" or "extra".
  final String kind;
  final int seconds;

  /// "14 min", "2 min"; a short one in seconds.
  String get length => seconds <= 0 ? '' : seconds < 60 ? '$seconds s' : spell((seconds / 60).round());
}

/// Films that belong together, in the order of the story.
class Together {
  const Together(this.name, this.items, {this.id = '', this.about = '', this.picture = '', this.wide = '', this.seconds = 0});
  final String id, name, about, picture, wide;
  final List<Item> items;

  /// All of them.
  final int seconds;

  /// "3 movies, 5 h 20 min"
  String get line => [items.every((i) => i.kind == Kind.movie) ? '${items.length} movies' : '${items.length} titles', if (seconds >= 60) spell(seconds ~/ 60)].join(', ');

  /// The first that is not seen yet, or the first of all.
  Item next(bool Function(String id) seen) => items.where((i) => !seen(i.id)).firstOrNull ?? items.first;
}

/// What a page of a film or show has below its first screen.
class TitleFacts {
  const TitleFacts({this.logo = '', this.age = '', this.tagline = '', this.original = '', this.roles = const [], this.awards = const [], this.languages = const [], this.countries = const [], this.places = const [], this.after = const [], this.music = const [], this.companies = const [],
    this.cost = '', this.earned = '', this.state = '', this.next, this.extras = const [], this.from = const [], this.links = const []});

  /// Its name as somebody drew it.
  final String logo;
  final String age, tagline, original, cost, earned;

  /// Of a show: "Running", "Ended" and so on, or ''.
  final String state;
  final List<Role> roles;
  final List<Award> awards;
  final List<String> languages, countries, places, after, music, companies, from;
  final NextEpisode? next;
  final List<Extra> extras;

  /// Pages about it: a name and an address.
  final List<(String, String)> links;
}

class EpisodeFacts {
  const EpisodeFacts({required this.season, required this.number, this.name = '', this.about = '', this.date, this.minutes = 0, this.still = '', this.stills = const [], this.marks = const [], this.finale = '', this.guests = const [], this.directors = const [], this.writers = const [], this.reviews = const [], this.from = const []});
  final int season, number, minutes;
  final String name, about, still;

  /// "series", "season", "middle" or ''.
  final String finale;
  final DateTime? date;
  final List<String> stills, directors, writers, from;
  final List<Mark> marks;
  final List<Role> guests;
  final List<Review> reviews;

  /// What others tell joined to it. The service comes first, and somebody both know is named once, with the part whoever knows it says.
  EpisodeFacts and(EpisodeFacts x) => EpisodeFacts(season: season, number: number, name: x.name, about: about.isNotEmpty ? about : x.about, date: date ?? x.date, minutes: minutes > 0 ? minutes : x.minutes, still: still.isNotEmpty ? still : x.still, stills: x.stills, marks: sorted([...x.marks, ...marks]), finale: x.finale,
    guests: [
      for (final g in guests) if (x.guests.where((o) => _same(o.name, g.name)).firstOrNull case final o?) Role(g.name, id: g.id, part: g.part.isNotEmpty ? g.part : o.part, job: g.job, picture: g.picture.isNotEmpty ? g.picture : o.picture) else g,
      for (final o in x.guests) if (!guests.any((g) => _same(o.name, g.name))) o,
    ], directors: directors.isNotEmpty ? directors : x.directors, writers: writers.isNotEmpty ? writers : x.writers, reviews: x.reviews, from: x.from);
  static bool _same(String a, String b) => SeasonFacts._tidy(a) == SeasonFacts._tidy(b);

  bool shown(DateTime now) => date == null ? marks.isNotEmpty : !date!.isAfter(now);
}

class SeasonFacts {
  const SeasonFacts(this.number, {this.name = '', this.about = '', this.picture = '', this.date, this.ended, this.marks = const [], this.episodes = const [], this.from = const []});
  final int number;
  final String name, about, picture;
  final DateTime? date, ended;
  final List<Mark> marks;
  final List<EpisodeFacts> episodes;
  final List<String> from;

  /// What is known of this episode of the service. Places count in different ways, so a name or a day has to agree when both have one.
  EpisodeFacts? of(Episode e) {
    bool same(EpisodeFacts x) => _tidy(x.name) == _tidy(e.name);
    bool near(EpisodeFacts x) => x.date != null && e.date != null && x.date!.difference(e.date!).inDays.abs() < 3;
    final named = e.name.isNotEmpty && !RegExp(r'^Episode \d+$').hasMatch(e.name);
    for (final x in episodes) {
      if (x.number != e.number) continue;
      final clear = named && x.name.isNotEmpty || e.date != null && x.date != null;
      if (!clear || named && same(x) || near(x)) return x;
      // In another language the name is another one: then only a day can say that it is wrong.
      if (e.date == null || x.date == null) return x;
    }
    return named ? episodes.where(same).firstOrNull : null;
  }
  static String _tidy(String s) => s.toLowerCase().replaceAll(RegExp(r'[^\p{L}\p{N}]', unicode: true), '');
}

/// Something somebody worked on; [item] when it is among the person's own titles.
class Work {
  const Work(this.name, {this.item, this.show = false, this.year = 0, this.part = '', this.jobs = const [], this.marks = const []});
  final Item? item;
  final bool show;
  final String name, part;
  final int year;

  /// "Actor", "Voice", "Director", "Writer", "Creator", "Composer", "Producer".
  final List<String> jobs;
  final List<Mark> marks;
}

class Somebody {
  const Somebody(this.name, {this.about = '', this.picture = '', this.credit = '', this.born = '', this.bornIn = '', this.died = '', this.jobs = const [], this.awards = const [], this.here = const [], this.works = const [], this.from = const []});

  /// [born] and [died] as exact as they are known: "1951-04-02", "1951".
  final String name, about, picture, credit, born, bornIn, died;
  final List<String> jobs, from;
  final List<Award> awards;

  /// The person's own titles they are in, with their part.
  final List<(Item, String)> here;

  /// The best known first.
  final List<Work> works;

  /// "Actor and director, born 1951 in Stavanger"
  String get line {
    final l = <String>{for (final j in jobs) ?_job(j)}.take(3).toList(), b = born.length < 4 ? '' : born.substring(0, 4), d = died.length < 4 ? '' : died.substring(0, 4);
    final life = [if (b.isNotEmpty || bornIn.isNotEmpty) ['born', if (b.isNotEmpty) b, if (bornIn.isNotEmpty) 'in $bornIn'].join(' '), if (d.isNotEmpty) 'died $d'];
    final s = [if (l.isNotEmpty) together(l), ...life].join(', ');
    return s.isEmpty ? '' : s[0].toUpperCase() + s.substring(1);
  }
  static String? _job(String j) {
    final s = j.toLowerCase();
    if (s.contains('actor') || s.contains('actress')) return 'actor';
    if (s.contains('director') && !s.contains('art') && !s.contains('music')) return 'director';
    if (s.contains('writer')) return 'writer';
    if (s.contains('composer')) return 'composer';
    if (s.contains('producer')) return 'producer';
    return null;
  }
}

/// Each place once, however many asked it: "TVmaze" and "TVmaze (CC BY-SA)" are the same, and the one with its licence stays.
List<String> once(Iterable<String> from) {
  String bare(String s) => s.split(' (').first.trim();
  final o = <String, String>{};
  for (final f in from) { final k = bare(f); if (k.isNotEmpty && (o[k] == null || o[k]!.length < f.trim().length)) o[k] = f.trim(); }
  return o.values.toList();
}

/// "Norway, Sweden and Canada"
String together(List<String> l) => l.length < 2 ? l.join() : '${l.take(l.length - 1).join(', ')} and ${l.last}';

/// Always in the same order, each place once: the first that says something counts.
List<Mark> sorted(Iterable<Mark> l) {
  const order = ['Rotten Tomatoes', 'IMDb', 'Metacritic', 'TMDB', 'TVmaze', 'Trakt', 'CinemaScore'];
  int at(Mark m) { final i = order.indexOf(m.from); return i < 0 ? order.length : i; }
  final o = <String, Mark>{for (final m in l.toList().reversed) m.from: m}.values.toList().reversed.toList();
  return [for (var i = 0; i <= order.length; i++) ...o.where((m) => at(m) == i)];
}

/// The one place that says most about these: marks are only compared when they come from the same one.
String oneSource(Iterable<List<Mark>> all) {
  final n = <String, int>{};
  for (final l in all) { for (final m in l) { if (m.ten > 0) n[m.from] = (n[m.from] ?? 0) + 1; } }
  if (n.isEmpty) return '';
  // TVmaze knows single episodes best.
  final most = n.values.reduce(max);
  if ((n['TVmaze'] ?? 0) * 2 >= most) return 'TVmaze';
  return n.entries.firstWhere((e) => e.value == most).key;
}
Mark? markOf(List<Mark> l, String from) => l.where((m) => m.from == from && m.ten > 0).firstOrNull;

/// The first sentence of a story, and what comes after it: before somebody has seen an episode only the first one is clear.
(String, String) opening(String story) {
  final s = story.trim();
  for (final m in RegExp(r'[.!?…]["”’»)]*\s+(?=["“‘«(]?[\p{Lu}\p{N}])', unicode: true).allMatches(s)) {
    final first = s.substring(0, m.end).trim();
    // "Dr. Lund" and "J. Lund" are not ends.
    if (first.length > 24 && !RegExp(r'(^|\s)(\p{Lu}|Dr|Mr|Mrs|Ms|St|Jr|Sr|Prof|No|vs)\.$', unicode: true).hasMatch(first)) return (first, s.substring(m.end));
  }
  return (s, '');
}
/// What may stand on a page about an episode.
String clear(Episode e) => e.part >= 1 ? e.plot : opening(e.plot).$1;

/// "on Saturday", "tomorrow", "on 4 Mar", "on 4 Mar 2027"
String soon(DateTime d, DateTime now) {
  final n = DateTime.utc(d.year, d.month, d.day).difference(DateTime.utc(now.year, now.month, now.day)).inDays;
  if (n == 0) return 'today';
  if (n == 1) return 'tomorrow';
  if (n > 1 && n < 7) return 'on ${const ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'][d.weekday - 1]}';
  final s = day(d);
  return 'on ${d.year == now.year ? s.substring(0, s.length - 5) : s}';
}

/// "$12 million", "1.4 billion NOK"
String money(int amount, String currency) {
  final (n, word) = amount >= 1000000000 ? (amount / 1e9, ' billion') : amount >= 1000000 ? (amount / 1e6, ' million') : (amount / 1e3, ',000');
  if (amount < 10000) return '';
  final s = '${n >= 100 || word.startsWith(',') ? n.round() : (n * 10).round() / 10}'.replaceFirst(RegExp(r'\.0$'), '') + word;
  return switch (currency) { 'USD' => '\$$s', 'EUR' => '€$s', 'GBP' => '£$s', 'JPY' => '¥$s', _ => '$s $currency' };
}

/// "FSK 12" and "DE-12" are 12; "PG-13" and "TV-MA" stay as they are.
String ageBox(String s) {
  final m = RegExp(r'^(?:FSK|USK|[A-Z]{2})[ :-]*(\d{1,2})$', caseSensitive: false).firstMatch(s.trim());
  return m != null && !s.toUpperCase().startsWith('PG') && !s.toUpperCase().startsWith('TV') ? m[1]! : s.trim().length > 7 ? '' : s.trim();
}
