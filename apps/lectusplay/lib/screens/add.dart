import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' hide Step;

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import '../pick.dart';
import '../start.dart' show Arriving;
import '../strip.dart' show Beside;
import 'devices.dart' show DevicesScreen, homeOf;
import 'login.dart' show LoginPage;
import 'services.dart';
import 'sign_in.dart';

part 'add_forms.dart';

/// "Add what you watch": everything that can be watched here, as six big choices.
class AddScreen extends StatelessWidget {
  const AddScreen({super.key, this.first = false});

  /// Nothing to go back to: there is nothing to watch yet.
  final bool first;

  /// "From another device": joining LectusPlay Home, or what is there already (lib/screens/devices.dart).
  static void devices(BuildContext context) => Go.to(context, homeOf(LibraryOf.read(context)).joined ? const DevicesScreen() : const LoginPage());

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context), pad = MediaQuery.paddingOf(context), room = Room.of(context), side = room.aside(size) && room != Room.phone && !first;
    final left = side ? 104.0 : max(room.side, pad.left + 20), right = side && size.width > 1280 ? 104.0 : max(room.side, pad.right + 20), wide = size.width - left - right;
    final across = wide >= 640 ? 3 : 2, gap = room == Room.phone ? 12.0 : 18.0, small = room == Room.phone, big = MediaQuery.textScalerOf(context).scale(1);
    final high = (small ? 160.0 : 190.0) + (big - 1) * 90, rows = ((kIsWeb ? 5 : 6) / across).ceil(), all = 62 + rows * high + (rows - 1) * gap;
    final tiles = [
      ('tv', 'TV service', 'Xtream login', () => Go.to(context, const SignInScreen(only: true))),
      ('list', 'Playlist', kIsWeb ? 'M3U link' : 'M3U link or file', () => Go.to(context, const PlaylistForm())),
      ('server', 'Jellyfin or Emby', 'Your media server', () => Go.to(context, const MediaForm())),
      ('folder', 'Folder', Folders.one.there ? 'Films on this computer or your server' : 'Films on your server', () => Go.to(context, const FolderForm())),
      ('link', 'Link', 'One film or channel', () => Go.to(context, const LinkForm())),
      if (!kIsWeb) ('sync', 'From another device', 'Everything you have there', () => devices(context)), // here it is there already
    ];
    final top = max(pad.top, small ? 12.0 : 28.0);
    final page = Stack(fit: StackFit.expand, children: [
      const _Light(),
      SingleChildScrollView(padding: EdgeInsets.fromLTRB(left, top, right, pad.bottom + 28), child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Align(alignment: Alignment.centerLeft, child: first ? const Logo(height: 44) : side ? const SizedBox(height: 44) : Round('left', 'Back', () => Go.back(context))),
        // In the middle where there is room, a little above it as the eye expects.
        SizedBox(height: max(small ? 22 : 30, (size.height - all) * .5 - top - 44 - 10)),
        Semantics(header: true, child: Text('Add what you watch', style: type(small ? 32 : 48, 700, const Color(0xFFFFFFFF), small ? 40 : 62, -.6))),
        SizedBox(height: small ? 20 : 32),
        for (var y = 0; y < rows; y++) Padding(padding: EdgeInsets.only(bottom: gap), child: Row(spacing: gap, children: [
          for (final (i, (icon, name, note, go)) in tiles.skip(y * across).take(across).indexed) Expanded(child: _Tile(icon, name, note, go, high: high, autofocus: y == 0 && i == 0)),
        ])),
      ])),
    ]);
    return Scaffold(backgroundColor: const Color(0xFF000000), body: side ? Beside(here: '', child: page) : page);
  }
}

class _Tile extends StatelessWidget {
  const _Tile(this.icon, this.name, this.note, this.onTap, {required this.high, this.autofocus = false});
  final String icon, name, note;
  final VoidCallback onTap;
  final double high;
  final bool autofocus;
  @override
  Widget build(BuildContext context) {
    final small = Room.of(context) == Room.phone;
    return Press(label: '$name, $note', onTap: onTap, radius: 22, autofocus: autofocus, child: Container(
      height: high, padding: EdgeInsets.all(small ? 18 : 24), decoration: BoxDecoration(color: const Color(0x14FFFFFF), borderRadius: BorderRadius.circular(22)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Ic(icon, size: small ? 28 : 34), const Spacer(),
        Text(name, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(small ? 17 : 19, 700)), const SizedBox(height: 2),
        Text(note, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.soft, 18)),
      ])));
  }
}

/// The purple light of the drawing: over the right half, gone before the lower choices.
class _Light extends StatelessWidget {
  const _Light();
  @override
  Widget build(BuildContext context) => const RepaintBoundary(child: DecoratedBox(decoration: BoxDecoration(gradient: RadialGradient(
    center: Alignment(.36, -1), radius: .78, colors: [Color(0xFF4C1D95), Color(0xF24A1A92), Color(0x804A1A92), Color(0x1F4A1A92), Color(0x004A1A92)], stops: [0, .38, .62, .84, 1]))));
}
