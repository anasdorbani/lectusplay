import 'shares.dart';
import 'channels.dart';
import 'data.dart';
import 'demo_live.dart';

/// Hidden channels, own groups, names and guides of the sample service.
mixin DemoChannels on DemoLive implements OwnChannels, Shares {
  final _shared = <String>{};
  @override
  bool shares(String sid) => _shared.contains(sid);
  @override
  void share(String sid, bool on) { on ? _shared.add(sid) : _shared.remove(sid); notifyListeners(); }
  final gone = <String>{};
  final goneGroups = <String>{};
  final made = <(String, String, List<String>)>[];
  /// How loud, and when earlier programmes begin.
  final tuned = <String, (int, int)>{};
  final words = <String, ({String? name, String? guide, int? shift})>{};
  final _newest = <String>{};
  int _turns = 0;
  void _new() { _turns++; notifyListeners(); }

  Channel dressed(Channel c) => words[c.id]?.name == null ? c : Channel(id: c.id, name: words[c.id]!.name!, number: c.number, logo: c.logo, picture: c.picture, color: c.color, group: c.group, replayDays: c.replayDays, region: c.region);
  bool there(Channel c) => !gone.contains(c.id) && !goneGroups.contains(c.group);

  @override
  int get channelTurn => _turns;
  @override
  List<OwnGroup> get ownGroups => [for (final g in made) OwnGroup(g.$1, g.$2, _in(g.$3).length)];
  @override
  int get hiddenCount => gone.length + goneGroups.length;
  List<Channel> _in(List<String> ids) => [for (final id in ids) for (final c in samples) if (c.id == id && there(c)) dressed(c)];

  @override
  Future<List<Channel>> ownChannels(String id) async => _in(made.where((g) => g.$1 == id).firstOrNull?.$3 ?? const []);
  @override
  Future<HiddenOnes> hidden() async => HiddenOnes([for (final c in samples) if (gone.contains(c.id)) dressed(c)], [for (final g in goneGroups) (code: g, name: g, count: samples.where((c) => c.group == g).length)]);
  @override
  Future<void> hide(List<String> ids, bool on) async { on ? gone.addAll(ids) : gone.removeAll(ids); _new(); }
  @override
  Future<void> hideGroup(String code, bool on) async { on ? goneGroups.add(code) : goneGroups.remove(code); _new(); }

  @override
  Future<String> putGroup(String? id, String name, List<String> channels) async {
    final i = made.indexWhere((g) => g.$1 == id), g = (id ?? 'own${made.length + _turns}', name, [...channels]);
    i < 0 ? made.add(g) : made[i] = g;
    _new();
    return g.$1;
  }
  @override
  Future<void> removeGroup(String id) async { made.removeWhere((g) => g.$1 == id); _new(); }
  @override
  Future<void> orderGroups(List<String> ids) async { made.sort((a, b) => ids.indexOf(a.$1).compareTo(ids.indexOf(b.$1))); _new(); }
  @override
  Future<void> place(String id, String beside, {required bool after}) async {}

  ChannelSaid? _said(Channel c) => ChannelSaid(dressed(c), called: 'UK: ${c.name.toUpperCase()} HD', name: words[c.id]?.name, guide: words[c.id]?.guide, shift: words[c.id]?.shift, gain: tuned[c.id]?.$1 ?? 0, past: tuned[c.id]?.$2 ?? 0);
  @override
  Future<ChannelSaid?> said(String id) async => switch (samples.where((c) => c.id == id).firstOrNull) { final c? => _said(c), null => null };
  @override
  Future<List<ChannelSaid>> allSaid() async => [for (final c in samples) if (words[c.id] != null || tuned[c.id] != null) ?_said(c)];
  @override
  Future<void> say(String id, {String? name, String? guide, int? shift, int gain = 0, int past = 0}) async {
    gain == 0 && past == 0 ? tuned.remove(id) : tuned[id] = (gain, past);
    name == null && guide == null && shift == null ? words.remove(id) : words[id] = (name: name, guide: guide, shift: shift);
    _new();
  }

  @override
  Future<List<({String id, String name})>> guidesFor(String id, String words, {bool far = false}) async {
    final mine = samples.firstWhere((c) => c.id == id), l = [for (final c in [mine, ...samples.where((c) => c.id != id)]) (id: c.id, name: c.id == id ? '${c.name} HD' : c.name)];
    return words.isEmpty ? l.take(6).toList() : [for (final g in l) if (g.name.toLowerCase().contains(words.toLowerCase())) g];
  }
  @override
  Future<void> readGuides(String id, List<String> guides) async {}
  @override
  Future<List<Programme>> guideSays(String id, String guide) async => guide.isEmpty ? const [] : programmes0(samples.firstWhere((c) => c.id == guide));

  /// The guide as it is sent.
  List<Programme> programmes0(Channel c);

  @override
  bool newestFirst(Item show) => _newest.contains(show.id);
  @override
  Future<void> showNewestFirst(Item show, bool on) async { on ? _newest.add(show.id) : _newest.remove(show.id); notifyListeners(); }
}
