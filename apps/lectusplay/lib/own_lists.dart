import 'data.dart';
import 'setup.dart';

/// A list that somebody keeps at Trakt, MDBList, Simkl or TMDB.
class OwnList {
  const OwnList(this.from, this.id, this.name, {this.count = 0});

  /// "trakt", "mdblist", "simkl" or "tmdb".
  final String from, id, name;
  final int count;
  String get key => '$from:$id';
  String get place => places[from] ?? from;
  static const places = {'trakt': 'Trakt', 'mdblist': 'MDBList', 'simkl': 'Simkl', 'tmdb': 'TMDB'};
  List<String> toJson() => [from, id, name];
  static OwnList? of(dynamic j) => j is List && j.length > 2 && j.take(3).every((x) => x is String) ? OwnList(j[0] as String, j[1] as String, j[2] as String) : null;
}

/// What somebody keeps at those places: their lists as rows of Home, what they have seen there, and what they thought of it. `ownListsOf(lib)`.
abstract interface class OwnLists {
  /// Whether somebody is signed in there.
  bool signedIn(String from);

  /// Those on Home, in their order.
  List<OwnList> get onHome;
  void putOnHome(List<OwnList> all);

  /// What is there of each of [onHome], by [OwnList.key].
  Map<String, List<Item>> get ownRows;

  /// All lists they have there. One sentence is thrown when it does not answer.
  Future<List<OwnList>> listsAt(String from);

  /// The list behind an address; throws a sentence too.
  Future<OwnList> listBehind(String link);

  /// Marks here what was seen there, and says how many titles that were.
  Future<int> bringSeen(String from, {void Function(int done, int all)? tell});

  /// Out of ten; 0 when they said nothing. It is told wherever they are signed in.
  int rated(Item item);
  void rate(Item item, int mark);

  Future<TraktSign> simklSign();
  Future<bool> simklTry(TraktSign sign);
  void simklLeave();
}

OwnLists? ownListsOf(Library lib) => lib is OwnLists ? lib as OwnLists : null;
