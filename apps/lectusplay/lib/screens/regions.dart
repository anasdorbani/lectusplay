import 'package:flutter/widgets.dart';

import '../data.dart';
import '../look.dart';
import '../parts.dart';

/// "All", then the languages or regions of the channels; nothing when there are not at least two. For Live, the search there, and "On now" on Home.
class RegionChips extends StatefulWidget {
  const RegionChips({super.key, this.pad = EdgeInsets.zero, this.after = 0});

  /// Room before the first and after the last, inside what scrolls.
  final EdgeInsets pad;

  /// Room below, only when there are chips.
  final double after;
  static const high = 36.0;
  static bool any(BuildContext context) => LibraryOf.of(context).regions.isNotEmpty;
  @override
  State<RegionChips> createState() => _RegionChipsState();
}

class _RegionChipsState extends State<RegionChips> {
  /// The chosen one is in sight from the start, however many there are.
  final _on = GlobalKey();
  @override
  void initState() { super.initState(); WidgetsBinding.instance.addPostFrameCallback((_) { if (_on.currentContext case final c?) Scrollable.ensureVisible(c, alignment: .5); }); }
  @override
  Widget build(BuildContext context) {
    final lib = LibraryOf.of(context), all = lib.regions, now = lib.region;
    if (all.isEmpty) return const SizedBox.shrink();
    Widget chip(String name, String value, [int? count]) {
      final on = value == now;
      return Padding(key: on ? _on : null, padding: const EdgeInsets.only(right: 8), child: Press(label: count == null ? 'All languages' : '$name, $count channels', chosen: on, onTap: () => lib.region = value, radius: RegionChips.high / 2, child: AnimatedContainer(
        duration: const Duration(milliseconds: 160), height: RegionChips.high, padding: const EdgeInsets.symmetric(horizontal: 15), alignment: Alignment.center,
        decoration: BoxDecoration(color: on ? const Color(0xFFFFFFFF) : Hue.glass, borderRadius: BorderRadius.circular(RegionChips.high / 2)),
        child: Text(name, maxLines: 1, style: type(15, 600, on ? Hue.ink : const Color(0xFFFFFFFF), 20)))));
    }
    return Padding(padding: EdgeInsets.only(bottom: widget.after), child: SizedBox(height: RegionChips.high, child: SingleChildScrollView(
      scrollDirection: Axis.horizontal, padding: widget.pad, clipBehavior: widget.pad == EdgeInsets.zero ? Clip.hardEdge : Clip.none, child: Row(children: [chip('All', ''), for (final r in all) chip(r.name, r.name, r.count)]))));
  }
}
