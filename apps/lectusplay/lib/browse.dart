import 'data.dart';

/// What the pages Home, Movies, Shows and History ask for, besides [Library].
class Shelf {
  const Shelf(this.name, {this.note = '', this.items = const [], this.ask, this.apps = const [], this.notes = const {}});
  final String name, note;
  final List<Item> items;

  /// What "See all" opens.
  final Ask? ask;

  /// This row is the streaming services.
  final List<App> apps;

  /// A few words on a poster, by the title's id: "S2 E9  today".
  final Map<String, String> notes;
}

/// A streaming service: how much of it there is, and what people know best on it.
class App {
  const App(this.code, this.name, this.count, this.top);
  final String code, name;
  final int count;
  final List<Item> top;
}

/// Something to choose in the filter, and how many titles it leaves.
class Group {
  const Group(this.code, this.name, [this.count = 0]);
  final String code, name;
  final int count;
}

class Choices {
  const Choices({this.kinds = const [], this.apps = const [], this.categories = const [], this.languages = const []});
  final List<Group> kinds, apps, categories, languages;
}

/// What the filter is set to. Empty and 0 mean anything.
class Ask {
  const Ask({this.kind, this.app, this.category, this.language, this.quality = 0, this.year = 0, this.rating = 0, this.sort = 0, this.all = false});
  final Group? kind, app, category, language;
  final int quality, year, rating, sort;

  /// Everything, in one long page.
  final bool all;
  static const sorts = ['Popular', 'Newest added', 'Name', 'Rating', 'Year'], years = ['Any', '2020s', '2010s', '2000s', 'Older'], ratings = ['Any', '6 and up', '7 and up', '8 and up'], qualities = ['Any', '4K', 'HD'];

  /// Nothing is chosen, so the page shows its rows.
  bool get none => !all && kind == null && app == null && category == null && language == null && quality + year + rating + sort == 0;

  /// "Comedy, Netflix, 4K"
  String get words => [?kind?.name, ?app?.name, ?category?.name, ?language?.name, if (quality > 0) qualities[quality], if (year > 0) years[year], if (rating > 0) ratings[rating], if (sort > 0 && kind == null && app == null) sorts[sort]].join(', ');
  Ask but({Group? Function()? kind, Group? Function()? app, Group? Function()? category, Group? Function()? language, int? quality, int? year, int? rating, int? sort}) => Ask(
    kind: kind == null ? this.kind : kind(), app: app == null ? this.app : app(), category: category == null ? this.category : category(), language: language == null ? this.language : language(),
    quality: quality ?? this.quality, year: year ?? this.year, rating: rating ?? this.rating, sort: sort ?? this.sort, all: true);
  List<String> get codes => [?kind?.code, ?app?.code, ?category?.code, ?language?.code];
}

class Pageful {
  const Pageful(this.items, this.count);
  final List<Item> items;
  final int count;
}

/// Something that was watched.
class Been {
  const Been(this.item, this.when, {this.part = 0, this.done = false, this.left = 0, this.episode});
  final Item item;
  final DateTime when;
  final double part;
  final bool done;
  final int left;
  final Episode? episode;
}

abstract interface class Browse {
  /// The rows of Movies or Shows without Continue: For you or Best rated, the streaming services, Popular, Added lately, one for each kind.
  Future<List<Shelf>> shelves(Kind kind);
  Future<Choices> choices(Kind kind);
  Future<Pageful> page(Kind kind, Ask ask, {int from = 0, int count = 60});

  /// What was watched, the last first.
  List<Been> get history;
  bool watchedAll(String id);

  /// Marks a film, or these episodes of a show, as watched or not.
  void mark(Item item, bool done, {List<Episode> episodes = const []});
  void forgetTitle(String id);

  /// Clears what was watched with one service.
  void clearService(int service);
}

extension Pages on Library {
  Browse get pages => this as Browse;
}
