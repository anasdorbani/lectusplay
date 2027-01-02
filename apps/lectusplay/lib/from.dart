import 'package:material_ui/material_ui.dart';

import 'browse.dart';
import 'look.dart';
import 'parts.dart';

/// The colour of a streaming service's tile, by the name the core gives it. The name stands on it in our own letters, never a logo: those belong to the services. The same as From.java of the TV app.
const services = <String, int>{
  'Netflix': 0xFFB80710,
  'HBO Max': 0xFF2A1A6E,
  'Disney+': 0xFF0B2A6B,
  'Prime Video': 0xFF0A6CA8,
  'Apple TV+': 0xFF2C2C31,
  'Paramount+': 0xFF0A4FC4,
  'Hulu': 0xFF0C7A4A,
  'Peacock': 0xFF26262B,
  'Discovery+': 0xFF1B3FA8,
  'SkyShowtime': 0xFF4B1E8F,
  'Sky': 0xFF0B3F8F,
  'Starz': 0xFF17383F,
  'Showtime': 0xFF8F0F12,
  'Crunchyroll': 0xFFC2540A,
  'Canal+': 0xFF1C1C20,
  'TF1+': 0xFF16308A,
  'Viaplay': 0xFF7A1238,
  'Movistar+': 0xFF0A5E86,
  'Atresplayer': 0xFFA8360C,
  'Mediaset': 0xFF173A7A,
  'RaiPlay': 0xFF10406E,
  'ZDF': 0xFFA8480A,
  'ARD': 0xFF0F2F66,
  'Joyn': 0xFF4A1C8A,
  'Videoland': 0xFF9C1530,
  'NPO': 0xFFA84E0A,
  'Globoplay': 0xFFA3122A,
  'Kinopoisk': 0xFFB24708,
  'tabii': 0xFF0E6E5C,
  'BluTV': 0xFF0F5C9C,
  'Exxen': 0xFF7A6A08,
  'GAİN': 0xFF8A1450,
  'TV+': 0xFF135E9A,
  'Shahid': 0xFF0C6B5E,
  'TOD': 0xFF4A1A78,
  'OSN+': 0xFF5C1A6E,
  'DStv': 0xFF0C5A9E,
  'Showmax': 0xFF7A1660,
  'BritBox': 0xFF123A6E,
  'BET+': 0xFF33333A,
  'Crave': 0xFF0A5F96,
  'Lionsgate+': 0xFF3A2A10,
  'TV4 Play': 0xFF9C1A20,
  'TV 2 Play': 0xFF6E1A8A,
  'Ruutu': 0xFF0F6E66,
  'Strim': 0xFF3C2A8C,
  'VG+': 0xFF9C1414,
  'Telia Play': 0xFF5A1A8A,
  'Voyo': 0xFF1A4A9C,
  'StarDustTV': 0xFF5C1A5C,
  'DramaBite': 0xFF8A2440,
  'NetShort': 0xFF7A1A2A,
};

/// A streaming service as a tile of its colour with its name.
class AppTile extends StatelessWidget {
  const AppTile(this.app, {super.key, required this.width, required this.onTap, this.node, this.lit});
  final App app;
  final double width;
  final VoidCallback onTap;
  final FocusNode? node;
  final ValueChanged<bool>? lit;
  @override
  Widget build(BuildContext context) {
    final colour = services[app.name] ?? tone(app.name).toARGB32();
    final high = width * 9 / 16;
    final name = Padding(padding: EdgeInsets.symmetric(horizontal: width * .08), child: FittedBox(child: Text(app.name, style: type(width * .13, 700))));
    return Press(label: app.name, onTap: onTap, radius: 14, lift: true, node: node, lit: lit, child: ClipRRect(borderRadius: BorderRadius.circular(14), child: Container(
      width: width, height: high, color: Color(colour), alignment: Alignment.center,
      child: name)));
  }
}
