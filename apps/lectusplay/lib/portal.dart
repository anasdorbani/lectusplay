/// A Stalker portal: it knows a viewer by a MAC address instead of a name. Such a login is kept like an Xtream one, with that address as its username.
bool isPortal(String user, String password) => (password.isEmpty || password.contains(':')) && RegExp(r'^([0-9A-F]{2}:){5}[0-9A-F]{2}$').hasMatch(user);

/// What the name of a login is worked out from on every device (docs/home.md). Many portals may know the same MAC address.
String loginName(String user, String password, List<Object?> addresses) => isPortal(user, password)
  ? 'portal\n$user\n${Uri.tryParse('${addresses.firstOrNull ?? ''}')?.host.toLowerCase() ?? ''}' : 'xtream\n$user\n$password';

/// "00-1a-79-12-34-56" and the like as "00:1A:79:12:34:56"; null when it is none.
String? macOf(String typed) {
  final hex = typed.replaceAll(RegExp(r'[\s:.-]'), '').toUpperCase();
  return RegExp(r'^[0-9A-F]{12}$').hasMatch(hex) ? [for (var i = 0; i < 12; i += 2) hex.substring(i, i + 2)].join(':') : null;
}
