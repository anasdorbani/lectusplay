import 'dart:math';

import 'data.dart';

/// A group of one's own.
class OwnGroup {
  const OwnGroup(this.id, this.name, this.count);
  final String id, name;
  final int count;
}

/// What this person hid: whole categories, and channels one by one.
class HiddenOnes {
  const HiddenOnes([this.channels = const [], this.groups = const []]);
  final List<Channel> channels;
  final List<({String code, String name, int count})> groups;
  int get count => channels.length + groups.length;
}

/// What the household says of a channel; null is as the service says. [shift] is in minutes, more is later.
class ChannelSaid {
  const ChannelSaid(this.channel, {this.called = '', this.name, this.guide, this.shift, this.gain = 0, this.past = 0});
  final Channel channel;

  /// The name the service gives it.
  final String called;
  final String? name, guide;
  final int? shift;

  /// Decibels louder than it comes, and how many minutes after the guide its earlier programmes begin.
  final int gain, past;
}

/// "1 hour later", "30 minutes earlier"
String shiftWords(int minutes) {
  if (minutes == 0) return 'As the guide says';
  final n = minutes.abs(), h = n ~/ 60, m = n % 60;
  return '${[if (h > 0) h == 1 ? '1 hour' : '$h hours', if (m > 0) '$m minutes'].join(' ')} ${minutes > 0 ? 'later' : 'earlier'}';
}

/// A view of several channels that was kept: a group of one's own, which opens all of them at once.
bool isView(String id) => id.startsWith('view');
String newView() { final d = Random.secure(); return 'view${[for (var i = 0; i < 12; i++) d.nextInt(16).toRadixString(16)].join()}'; }

/// "2 minutes later"
String pastWords(int minutes) => minutes == 0 ? 'On time' : shiftWords(minutes);

/// Live TV as the household and this person want it (docs/home.md, "Live TV").
abstract interface class OwnChannels {
  /// Another number whenever any of it changed: then lists of channels are asked for again.
  int get channelTurn;
  List<OwnGroup> get ownGroups;
  int get hiddenCount;

  Future<List<Channel>> ownChannels(String id);
  Future<HiddenOnes> hidden();
  Future<void> hide(List<String> ids, bool on);

  /// [code] is that of [HiddenOnes.groups]; of a category that is shown, its name.
  Future<void> hideGroup(String code, bool on);

  /// Makes a group, or changes the one with this [id]. Throws a sentence when it is too large.
  Future<String> putGroup(String? id, String name, List<String> channels);
  Future<void> removeGroup(String id);
  Future<void> orderGroups(List<String> ids);

  /// Puts a channel before or behind another one, in this person's order.
  Future<void> place(String id, String beside, {required bool after});

  Future<ChannelSaid?> said(String id);
  Future<List<ChannelSaid>> allSaid();

  /// All of it at once: what is null or 0 is as the service says.
  Future<void> say(String id, {String? name, String? guide, int? shift, int gain = 0, int past = 0});

  /// Guides for this channel, the likeliest first, or those called like [words]. [far] reads the names of the whole guide, which takes a moment.
  Future<List<({String id, String name})>> guidesFor(String id, String words, {bool far = false});

  /// Finds out what these say, where it is not known yet.
  Future<void> readGuides(String id, List<String> guides);
  Future<List<Programme>> guideSays(String id, String guide);

  /// Whether this person sees the newest episode of a show first.
  bool newestFirst(Item show);
  Future<void> showNewestFirst(Item show, bool on);
}
