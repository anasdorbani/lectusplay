/// A browser has no mpv (lib/engines/web.dart).
abstract final class MpvEngine {
  static void start() {}
}

/// Nor this one (lib/engines/web_sound.dart).
abstract final class MpvSounder {
  static void start() {}
}
