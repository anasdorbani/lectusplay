import 'data.dart';
import 'demo.dart';

/// Samples of what is taken along, for the design pictures and the tests: everything can be pressed.
class DemoDowns extends Downs {
  DemoDowns({this.alone = false, List<Down>? list, this.asked = true, this.offers = const [DownOffer(0, 18000000000, same: true), DownOffer(1, 4000000000), DownOffer(2, 1500000000)]}) : _list = [...?list];

  /// As on the boards: one of each kind.
  factory DemoDowns.full({bool alone = false}) {
    final f = Demo.films, s = Demo.showsAll.first;
    Down of(int i, String id, DownState state, {int bytes = 0, double part = 0, int left = -1, String waits = ''}) => Down(id: id, item: f[i], key: f[i].id, state: state, bytes: bytes, part: part, left: left, waits: waits, picture: f[i].poster);
    Down ep(int n, String name, String still, int minutes, DownState state, int bytes, {double part = 0}) => Down(id: 'k$n', item: s, key: s.id, state: state, bytes: bytes, part: part, byItself: true, picture: s.poster, episode: Episode(id: 'e$n', season: 1, number: n, name: name, picture: 'assets/demo/$still.jpg', minutes: minutes));
    return DemoDowns(alone: alone, list: [
      of(2, 'd1', DownState.coming, bytes: 4000000000, part: .62, left: 230), ep(3, 'A fair wind', 'show-5003', 49, DownState.here, 710000000), ep(4, 'Northeaster', 'show-5004', 51, DownState.here, 690000000), ep(5, 'Eight bells', 'show-5000', 44, DownState.coming, 640000000, part: .35),
      of(0, 'd2', DownState.here, bytes: 3800000000), of(9, 'd3', DownState.here, bytes: 2900000000), of(3, 'd4', DownState.waits, waits: 'wifi'),
    ]).._nexts.add(DownNext(s, 3));
  }

  final List<Down> _list;
  final _nexts = <DownNext>[];
  final List<DownOffer> offers;
  DownRules _rules = const DownRules();
  @override
  bool asked;
  @override
  bool get there => true;
  @override
  bool alone;
  @override
  List<Down> get list => _list;
  @override
  List<DownNext> get nexts => _nexts;
  @override
  DownRules get rules => _rules;
  @override
  DownRoom get room => const DownRoom(used: 14000000000, free: 52000000000, place: '/films');
  @override
  Future<List<DownOffer>> sizes(Item item, {Episode? episode, Version? version}) async => offers;
  @override
  Future<void> take(Item item, {List<Episode> episodes = const [], Version? version, int? size}) async {
    if (size != null) { asked = true; _rules = _rules.but(size: size); }
    for (final Episode? e in episodes.isEmpty ? [null] : episodes) {
      if (of(item, e) == null) _list.add(Down(id: 'n${_list.length}', item: item, key: item.id, episode: e, waits: 'row', picture: e?.picture ?? item.poster));
    }
    notifyListeners();
  }

  @override
  Future<bool> away(Down d) async { _list.removeWhere((x) => x.id == d.id); notifyListeners(); return true; }
  @override
  Future<void> keep(Item show, int next, {bool seenGo = true, Episode? from, Version? version}) async {
    _nexts.removeWhere((n) => n.item.id == show.id);
    if (next > 0) _nexts.add(DownNext(show, next, seenGo: seenGo));
    notifyListeners();
  }

  @override
  void set(DownRules r) { _rules = r; notifyListeners(); }
}
