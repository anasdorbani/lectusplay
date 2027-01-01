import 'package:flutter/widgets.dart';

import '../channels.dart';
import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart' hide Named;
import 'care_parts.dart' show Further, On;
import 'channel_own.dart';
import 'channel_page.dart';
import 'live_guide.dart' show Guides;
import 'pin.dart';
import 'own_groups.dart';

/// Settings, "Channels and guide": what only this person made of the channels, and what counts for everybody here.
class OwnChannelsPane extends StatefulWidget {
  const OwnChannelsPane({super.key});
  @override
  State<OwnChannelsPane> createState() => _OwnChannelsPaneState();
}

class _OwnChannelsPaneState extends State<OwnChannelsPane> {
  late final Library lib = LibraryOf.read(context);
  List<ChannelSaid> all = const [];
  int? loved;
  int turn = -1;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    if (ownOf(lib) case final o? when o.channelTurn != turn) { turn = o.channelTurn; _load(o); }
  }
  Future<void> _load(OwnChannels o) async {
    try {
      final f = await lib.channels(group: 'Favourites'), l = mayName(lib) ? await o.allSaid() : const <ChannelSaid>[];
      if (mounted) setState(() { all = l; loved = f.length; });
    } catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    final own = ownOf(LibraryOf.of(context));
    if (own == null) return const SizedBox.shrink();
    void said(String title, bool Function(ChannelSaid) which) => Further.to(context, title, SaidPane(which));
    int of(bool Function(ChannelSaid) f) => all.where(f).length;
    return Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Whose('Only you', myFace(lib, 26), pad: 0),
      On('eye_off', 'Hidden channels', value: '${own.hiddenCount}', () async { if (hiddenLocked(lib) && !await askPin(context) || !context.mounted) return; Further.to(context, 'Hidden channels', const Padding(padding: EdgeInsets.symmetric(horizontal: 20), child: HiddenPane())); }),
      On('layers', 'Your groups', value: '${own.ownGroups.length}', () => Go.to(context, const OwnGroupsScreen())),
      On('heart', 'Favourites', value: loved == null ? '' : '$loved', () => Further.to(context, 'Favourites', const Padding(padding: EdgeInsets.symmetric(horizontal: 20), child: LovedPane()))),
      if (mayName(lib)) ...[
        const SizedBox(height: 14), const Whose('Everyone here', house, pad: 0),
        On('pencil', 'Other names', value: '${of((s) => s.name != null)}', () => said('Other names', (s) => s.name != null)),
        On('list', 'Guides chosen by hand', value: '${of((s) => s.guide != null)}', () => said('Guides chosen by hand', (s) => s.guide != null)),
        On('clock', 'Times moved', value: '${of((s) => s.shift != null)}', () => said('Times moved', (s) => s.shift != null)),
      ],
    ]));
  }
}

/// The channels of which the household says something else than the service. Pressing one changes it.
class SaidPane extends StatefulWidget {
  const SaidPane(this.which, {super.key});
  final bool Function(ChannelSaid) which;
  @override
  State<SaidPane> createState() => _SaidPaneState();
}

class _SaidPaneState extends State<SaidPane> {
  late final Library lib = LibraryOf.read(context);
  late final guides = Guides(lib);
  List<ChannelSaid>? all;
  int turn = -1;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    LibraryOf.of(context);
    if (ownOf(lib) case final o? when o.channelTurn != turn) { turn = o.channelTurn; _load(o); }
  }
  Future<void> _load(OwnChannels o) async { try { final l = await o.allSaid(); if (mounted) setState(() => all = [for (final s in l) if (widget.which(s)) s]); } catch (_) {} }

  void _open(ChannelSaid s) {
    if (ChannelPage.whole(context)) { Go.to(context, ChannelPage(s.channel)); return; }
    // The first of them is what this list is about.
    if (s.name != null && widget.which(ChannelSaid(s.channel, name: s.name))) { anotherName(context, lib, s.channel); return; }
    Go.to(context, ChannelPage(s.channel, times: s.shift != null && widget.which(ChannelSaid(s.channel, shift: s.shift))));
  }

  @override
  Widget build(BuildContext context) {
    final l = all;
    if (l == null) return const SizedBox(height: 120);
    return Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (l.isEmpty) Text('All as the service says. Hold a channel in Live TV to change it.', style: type(16, 500, Hue.soft, 22)),
      for (final s in l) ChannelLine(s.channel, guides, onTap: () => _open(s), note: [if (s.name != null) 'The service says ${s.called}', if (s.guide != null) s.guide!.isEmpty ? 'No guide' : 'Guide chosen by hand', if (s.shift case final n?) shiftWords(n)].join(', '), end: const Ic('right', size: 20, color: Hue.dim)),
    ]));
  }
}

/// Favourites, with a heart that takes one out.
class LovedPane extends StatefulWidget {
  const LovedPane({super.key});
  @override
  State<LovedPane> createState() => _LovedPaneState();
}

class _LovedPaneState extends State<LovedPane> {
  late final Library lib = LibraryOf.read(context);
  late final guides = Guides(lib);
  List<Channel>? all;
  @override
  void initState() { super.initState(); lib.channels(group: 'Favourites').then((l) { if (mounted) setState(() => all = l); }, onError: (_) {}); }
  @override
  Widget build(BuildContext context) {
    LibraryOf.of(context);
    final l = all;
    if (l == null) return const SizedBox(height: 120);
    if (l.isEmpty) return Text('Press the heart of a channel to keep it here.', style: type(16, 500, Hue.soft));
    // One that was taken out stays until the page is left, so that it can be put back.
    return Column(children: [for (final c in l) ChannelLine(c, guides, button: Round(lib.saved(c.id) ? 'heart_full' : 'heart', '${lib.saved(c.id) ? 'Remove from favourites' : 'Add to favourites'}, ${c.name}', () => lib.save(c.id, !lib.saved(c.id)), inner: 22, color: const Color(0x00000000)))]);
  }
}
