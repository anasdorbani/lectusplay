import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import 'add.dart';
import 'sign_in.dart';

/// Whether anything here has channels, or will have them once it was read.
bool hasTv(Library lib) => lib.services.any((s) => s.channels > 0 || const {'xtream', 'm3u'}.contains(s.kind));

/// The place of Live TV while only films are here: it leads to where channels come from.
class NoTv extends StatelessWidget {
  const NoTv({super.key});
  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), small = room == Room.phone, z = Sizes.of(context);
    final left = room.aside(size) && !small ? z.left + pad.left : room.side + pad.left;
    return Lit('', name: 'Live TV', strength: .5, child: Center(child: SingleChildScrollView(padding: EdgeInsets.fromLTRB(left, pad.top + 24, left, pad.bottom + 90), child: ConstrainedBox(constraints: BoxConstraints(minWidth: max(0, size.width - left * 2)), child: Column(children: [
      Ic('tv', size: small ? 44 : 56, color: Hue.lilac), const SizedBox(height: 18),
      Semantics(header: true, child: Text('Live TV', textAlign: TextAlign.center, style: type(small ? 32 : 44, 700, const Color(0xFFFFFFFF), small ? 40 : 54, -.5))), const SizedBox(height: 8),
      Text('Channels come from a TV service or a playlist.', textAlign: TextAlign.center, style: type(small ? 16 : 18, 500, Hue.soft, small ? 23 : 26)), const SizedBox(height: 26),
      Wrap(alignment: WrapAlignment.center, spacing: 12, runSpacing: 12, children: [
        MainButton('Add a TV service', () => Go.to(context, const SignInScreen(only: true)), icon: 'plus'),
        Press(label: 'Add a playlist', radius: 26, onTap: () => Go.to(context, const PlaylistForm()), child: Container(height: 52, padding: const EdgeInsets.symmetric(horizontal: 24), decoration: BoxDecoration(color: Hue.glass, borderRadius: BorderRadius.circular(26)), child: Row(mainAxisSize: MainAxisSize.min, children: [Text('Add a playlist', style: type(17, 600))]))),
      ]),
    ])))));
  }
}
