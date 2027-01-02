import 'data.dart';

/// A smaller group of channels, such as one sports network inside Sports. Without [of] it is a category of the service itself.
class LiveGroup {
  const LiveGroup(this.name, this.count, {this.of = ''});
  final String name, of;
  final int count;
  @override
  bool operator ==(Object other) => other is LiveGroup && other.name == name && other.of == of;
  @override
  int get hashCode => Object.hash(name, of);
}

/// A match found in the guide, with every channel that shows it. Without [away] it is a race, or something else without two sides.
class Game {
  const Game(this.home, this.away, {this.league = '', this.sport = '', this.start, this.stop, this.on = const []});
  final String home, away, league, sport;

  /// Null when only the name of a channel tells of it.
  final DateTime? start, stop;
  final List<Airing> on;
  String get name => away.isEmpty ? home : '$home v $away';
  bool now(DateTime t) => start == null || !t.isBefore(start!) && t.isBefore(stop!);
  bool has(Iterable<String> teams) { final l = {for (final t in teams) teamKey(t)}; return l.contains(teamKey(home)) || l.contains(teamKey(away)); }
}

const _small = {'fc', 'afc', 'cf', 'sc', 'ac', 'bc', 'the', 'utd', 'united', 'club', 'de'};

/// A team's name without what one guide writes and another leaves out, as in core/src/events.rs.
String teamKey(String name) {
  final w = [for (final x in name.toLowerCase().split(RegExp(r'[^\p{L}\p{N}]+', unicode: true))) if (x.isNotEmpty) x], some = [for (final x in w) if (!_small.contains(x)) x];
  return (some.isEmpty ? w : some).join();
}

/// Sport in the guide, and the teams this person follows.
abstract interface class Matches {
  /// From now to a week ahead, the soonest first.
  Future<List<Game>> matches();
  List<String> get teams;
  void follow(String team, bool on);
}

/// What Live TV asks of a library besides its groups and channels.
abstract interface class LiveLibrary {
  /// The groups inside one such as Sports, the largest first and "Other" last; none when they would not help.
  Future<List<LiveGroup>> smaller(String group);

  /// The categories of the service, as it names them.
  Future<List<LiveGroup>> categories();
  Future<List<Channel>> inside(LiveGroup group);

  /// The channels watched last, the last one first.
  Future<List<Channel>> recent();

  /// How many screens the service of this title allows at a time; 0 when it does not say.
  int screens(String id);
}

/// Another text as soon as the channels are others: a service switched on or off, an update, or somebody else.
/// The pages of live TV stay open behind the others and ask again when it changes.
String channelsOf(Library lib) => '${lib.me.id} ${[for (final s in lib.services) if (s.on) '${s.id} ${s.updated} ${s.channels}'].join(',')} ${lib.groups('live').join('|')}';
