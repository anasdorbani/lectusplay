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
