part of 'player.dart';

/// Below the picture of a phone that stands: what it is, what can be done with it, and what comes next.
extension _Page on _PlayerScreenState {
  Widget _page(BuildContext context) {
    final a = About.of(playing, now: _now, item: item, episode: episode, asking: coming), i = playing.item, ep = playing.episode, live = playing.live, c = playing.channel, kept = _kept;
    final low = MediaQuery.viewPaddingOf(context).bottom, story = a.story, said = i != null && ep != null && a.facts.startsWith('${i.name}, s') ? 'S${a.facts.substring(i.name.length + 3)}' : a.facts;
    Widget pill(String icon, String text, VoidCallback tap, {String? label}) => Press(label: label ?? text, onTap: tap, radius: 22, child: Container(
      height: 44, padding: const EdgeInsets.symmetric(horizontal: 16), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(22)),
      child: Row(mainAxisSize: MainAxisSize.min, children: [Ic(icon, size: 18), const SizedBox(width: 8), Text(text, maxLines: 1, style: type(15, 600))])));
    final pills = [
      if (kept != null && ep == null && !live) pill(kept.$1 ? 'heart_full' : 'heart', kept.$1 ? 'Saved' : 'Save', kept.$2),
      if (i != null && !live && lib.downs.may(i)) UnconstrainedBox(child: SizedBox(width: 152, child: DownButton(i, episode: ep, version: version, size: 44, wide: true))),
      if ((i?.versions.length ?? 0) > 1) Builder(builder: (b) => pill('version', version?.name ?? 'Version', () => _versions(b), label: 'Version')),
      if (_canAsk && !_together) pill('users', 'Watch together', _askAlong),
      if (!live && !_together) pill('speed', '${_More._plain(e.speed)}×', () => _side(_speedPage), label: 'Speed'),
      pill('moon', 'Sleep timer', () => _side(_sleepPage)),
    ];
    final after = live ? guide.where((p) => p.start.isAfter(lib.now)).take(3).toList() : const <Programme>[];
    return Material(color: const Color(0xFF000000), child: CustomScrollView(key: const PageStorageKey('below'), slivers: [
      SliverPadding(padding: const EdgeInsets.fromLTRB(16, 8, 16, 0), sliver: SliverToBoxAdapter(child: Press(
        label: story.isEmpty ? a.title : '${a.title}, ${_told ? 'less' : 'more'}', onTap: story.isEmpty ? null : () { _told = !_told; _draw(); }, radius: 10, space: 4,
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Semantics(header: true, child: Text(a.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(20, 700, _white, 26))),
          const SizedBox(height: 4),
          Row(children: [
            Flexible(child: Text(said, maxLines: _told ? 3 : 1, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft))),
            if (a.rating case final r?) Padding(padding: const EdgeInsets.only(left: 10), child: Rated(r, size: 14)),
            if (story.isNotEmpty && !_told) Padding(padding: const EdgeInsets.only(left: 10), child: Text('...more', style: type(14, 600))),
          ]),
          if (_told && story.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 10), child: Text(story, style: type(15, 500, Hue.bright, 23))),
        ])))),
      if (live && c != null || ep != null && i != null) SliverPadding(padding: const EdgeInsets.fromLTRB(16, 14, 16, 0), sliver: SliverToBoxAdapter(child: Row(children: [
        Expanded(child: Press(label: live ? c!.name : 'Open ${i!.name}', onTap: live ? null : () => _toPage(i!), radius: 20, child: Row(children: [
          _Face(a, 42), const SizedBox(width: 12),
          Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(live ? c!.name : i!.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(16, 600)),
            Text(live ? c!.group : [if (i!.seasons > 0) i.seasons == 1 ? '1 season' : '${i.seasons} seasons', if (i.genre.isNotEmpty) i.genre.toLowerCase()].join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: type(13, 500, Hue.soft)),
          ])),
        ]))),
        if (kept != null) ...[const SizedBox(width: 12), Press(label: kept.$1 ? 'Saved' : 'Save', onTap: kept.$2, radius: 22, child: Container(
          height: 44, alignment: Alignment.center, padding: const EdgeInsets.symmetric(horizontal: 18), decoration: BoxDecoration(color: kept.$1 ? Hue.glass : _white, borderRadius: BorderRadius.circular(22)),
          child: Text(kept.$1 ? 'Saved' : 'Save', style: type(15, 600, kept.$1 ? _white : Hue.ink))))],
      ]))),
      SliverToBoxAdapter(child: SizedBox(height: 72, child: ListView.separated(scrollDirection: Axis.horizontal, padding: const EdgeInsets.fromLTRB(16, 14, 16, 14), itemCount: pills.length, separatorBuilder: (_, _) => const SizedBox(width: 8), itemBuilder: (_, n) => pills[n]))),
      if (after.isNotEmpty) SliverPadding(padding: const EdgeInsets.fromLTRB(16, 4, 16, 10), sliver: SliverList.list(children: [
        Semantics(header: true, child: Text('Later', style: type(18, 700))), const SizedBox(height: 6),
        for (final p in after) Padding(padding: const EdgeInsets.symmetric(vertical: 5), child: Row(children: [SizedBox(width: 62, child: Text(clock(p.start), style: type(15, 600, Hue.soft))), Expanded(child: Text(p.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: type(15, 600)))])),
      ])),
      if (_listed) PlayerStrip(key: const ValueKey('next'), down: true, playing: playing, side: 16, group: group, onGroup: (g) => group = g, onPick: _change),
      if (ep != null && i != null) SliverToBoxAdapter(child: Padding(padding: const EdgeInsets.only(top: 14), child: PlayerStrip(key: const ValueKey('like'), playing: playing, side: 16, similar: true, onPick: _change))),
      SliverToBoxAdapter(child: SizedBox(height: 24 + low)),
    ]));
  }
}
