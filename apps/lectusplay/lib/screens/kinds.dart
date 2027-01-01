import 'package:flutter/widgets.dart';

import '../data.dart';
import '../go.dart';
import '../look.dart';
import '../parts.dart';
import 'add.dart';

/// What the page of the services shows and offers for each kind of source.
extension Kinds on Service {
  bool get media => kind == 'plex' || kind == 'jellyfin' || kind == 'emby';

  /// A subscription.
  bool get subscribed => const {'xtream', 'm3u', 'file'}.contains(kind);
  String get icon => switch (kind) { 'xtream' => 'tv', 'm3u' || 'file' => 'list', 'folder' => 'folder', 'link' => 'link', _ => 'server' };

  /// "Jellyfin, Ada" or the folder; nothing for a login of a TV service.
  String get what => switch (kind) {
    'plex' => 'Plex, $about', 'jellyfin' => 'Jellyfin, $about', 'emby' => 'Emby, $about', 'folder' => about, 'home' => 'LectusPlay Home', 'file' => 'Playlist file', 'm3u' => 'Playlist link', 'link' => 'Added by their address', _ => about.isEmpty ? 'Xtream login' : about,
  };

  /// A login has an address and lists; a folder has a place.
  bool get hasAddresses => (kind == 'xtream' || kind == 'm3u' || media) && addresses.isNotEmpty;

  /// What stays when it is off, and what goes with it.
  String get off => switch (kind) { 'folder' || 'home' || 'file' || 'link' => 'Off. Its lists and history are kept.', _ => 'Off. Its login, lists and history are kept.' };
  String get gone => switch (kind) {
    'folder' || 'home' => 'Its lists and history are deleted from this device. The films stay where they are.',
    'link' => 'All your links and their history are deleted from this device.',
    'file' => 'Its lists and history are deleted from this device. The file stays where it is.',
    'plex' => 'Its lists and history are deleted from this device. Plex keeps your places. To take the key back, too, remove this device at plex.tv.',
    'jellyfin' || 'emby' => 'This device is signed out there, and its lists and history are deleted here. The server keeps your places.',
    _ => 'Its login, lists and history are deleted from this device.',
  };

  /// The line that changes how it is reached: icon, name, and what it does. Null when there is nothing to change.
  (String, String, VoidCallback)? change(BuildContext context) {
    final from = LibraryOf.read(context).login(id)?.other;
    return switch (kind) {
      'plex' => ('key', 'Sign in again', () => Go.to(context, PlexForm(service: id, known: from))),
      'jellyfin' || 'emby' => ('key', 'Sign in again', () => Go.to(context, MediaForm(service: id, known: from))),
      'folder' => ('folder', 'Choose the folder again', () => Go.to(context, FolderForm(service: id))),
      'file' => ('folder', 'Choose another file', () => Go.to(context, PlaylistForm(service: id))),
      'link' => ('link', 'Links', () => Go.to(context, const LinkForm())),
      'home' => null,
      _ => ('key', 'Change login', () => Go.signIn(context, service: id)),
    };
  }
}

/// The icon and the kind under the name of a service.
class KindLine extends StatelessWidget {
  const KindLine(this.service, {super.key});
  final Service service;
  @override
  Widget build(BuildContext context) => MergeSemantics(child: Row(children: [
    Ic(service.icon, size: 18, color: Hue.dim), const SizedBox(width: 8),
    Expanded(child: Text(service.what, maxLines: 2, overflow: TextOverflow.ellipsis, style: type(14, 500, Hue.dim, 18))),
  ]));
}
