import 'package:material_ui/material_ui.dart';

import 'browse.dart';
import 'look.dart';
import 'parts.dart';

/// The colour of a streaming service's tile and its logo, by the name the core gives it: a white mark (from_) or a picture for the whole tile (tile_). The same as From.java of the TV app.
const services = <String, (int, String)>{
  'Netflix': (0xFFB80710, 'from_netflix'),
  'HBO Max': (0xFF2A1A6E, 'from_hbo'),
  'Disney+': (0xFF0B2A6B, 'from_disney'),
  'Prime Video': (0xFF0A6CA8, 'from_prime'),
  'Apple TV+': (0xFF2C2C31, 'from_apple'),
  'Paramount+': (0xFF0A4FC4, 'from_paramount'),
  'Hulu': (0xFF0C7A4A, 'from_hulu'),
  'Peacock': (0xFF26262B, 'from_peacock'),
  'Discovery+': (0xFF1B3FA8, 'tile_discovery'),
  'SkyShowtime': (0xFF4B1E8F, 'tile_skyshowtime'),
  'Sky': (0xFF0B3F8F, 'from_sky'),
  'Starz': (0xFF17383F, 'from_starz'),
  'Showtime': (0xFF8F0F12, 'from_showtime'),
  'Crunchyroll': (0xFFC2540A, 'from_crunchyroll'),
  'Canal+': (0xFF1C1C20, 'from_canal'),
  'TF1+': (0xFF16308A, 'tile_tf1'),
  'Viaplay': (0xFF7A1238, 'from_viaplay'),
  'Movistar+': (0xFF0A5E86, 'from_movistar'),
  'Atresplayer': (0xFFA8360C, 'tile_atres'),
  'Mediaset': (0xFF173A7A, 'from_mediaset'),
  'RaiPlay': (0xFF10406E, 'tile_rai'),
  'ZDF': (0xFFA8480A, 'from_zdf'),
  'ARD': (0xFF0F2F66, 'tile_ard'),
  'Joyn': (0xFF4A1C8A, 'tile_joyn'),
  'Videoland': (0xFF9C1530, 'tile_videoland'),
  'NPO': (0xFFA84E0A, 'tile_npo'),
  'Globoplay': (0xFFA3122A, 'from_globoplay'),
  'Kinopoisk': (0xFFB24708, 'from_kinopoisk'),
  'tabii': (0xFF0E6E5C, 'tile_tabii'),
  'BluTV': (0xFF0F5C9C, 'from_blutv'),
  'Exxen': (0xFF7A6A08, 'tile_exxen'),
  'GAİN': (0xFF8A1450, 'tile_gain'),
  'TV+': (0xFF135E9A, 'tile_tvplus'),
  'Shahid': (0xFF0C6B5E, 'tile_shahid'),
  'TOD': (0xFF4A1A78, 'tile_tod'),
  'OSN+': (0xFF5C1A6E, 'tile_osn'),
  'DStv': (0xFF0C5A9E, 'tile_dstv'),
  'Showmax': (0xFF7A1660, 'from_showmax'),
  'BritBox': (0xFF123A6E, 'tile_britbox'),
  'BET+': (0xFF33333A, 'from_bet'),
  'Crave': (0xFF0A5F96, 'tile_crave'),
  'Lionsgate+': (0xFF3A2A10, 'from_lionsgate'),
  'TV4 Play': (0xFF9C1A20, 'tile_tv4'),
  'TV 2 Play': (0xFF6E1A8A, 'tile_tv2'),
  'Ruutu': (0xFF0F6E66, 'tile_ruutu'),
  'Strim': (0xFF3C2A8C, 'tile_strim'),
  'VG+': (0xFF9C1414, 'tile_vg'),
  'Telia Play': (0xFF5A1A8A, 'tile_telia'),
  'Voyo': (0xFF1A4A9C, 'tile_voyo'),
  'StarDustTV': (0xFF5C1A5C, 'tile_stardust'),
  'DramaBite': (0xFF8A2440, 'tile_dramabite'),
  'NetShort': (0xFF7A1A2A, 'tile_netshort'),
};

/// A streaming service as a tile of its colour with its logo.
class AppTile extends StatelessWidget {
  const AppTile(this.app, {super.key, required this.width, required this.onTap, this.node, this.lit});
  final App app;
  final double width;
  final VoidCallback onTap;
  final FocusNode? node;
  final ValueChanged<bool>? lit;
  @override
  Widget build(BuildContext context) {
    final (colour, logo) = services[app.name] ?? (tone(app.name).toARGB32(), '');
    final high = width * 9 / 16;
    final name = Padding(padding: EdgeInsets.symmetric(horizontal: width * .08), child: FittedBox(child: Text(app.name, style: type(width * .13, 700))));
    return Press(label: app.name, onTap: onTap, radius: 14, lift: true, node: node, lit: lit, child: ClipRRect(borderRadius: BorderRadius.circular(14), child: Container(
      width: width, height: high, color: Color(colour), alignment: Alignment.center,
      child: logo.startsWith('tile_') ? Image.asset('assets/from/$logo.webp', width: width, height: high, fit: BoxFit.cover, filterQuality: FilterQuality.medium, errorBuilder: (_, _, _) => name)
        : logo.isEmpty ? name : FractionallySizedBox(widthFactor: .62, heightFactor: .5, child: Image.asset('assets/from/$logo.png', fit: BoxFit.contain, filterQuality: FilterQuality.medium, errorBuilder: (_, _, _) => name)))));
  }
}
