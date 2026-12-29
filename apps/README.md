# LectusPlay for phones, tablets and computers

| Folder | What it is |
| --- | --- |
| `design` | The screens, drawn before they were built. `python3 design/build.py` makes the pages again, `python3 design/see.py NAME` takes a picture of one. |
| `lectusplay` | The app, in Flutter: Android, iPhone, iPad, Windows, macOS, Linux. |
| `core` | The shared part in Rust: logins, playlists, the guide, tidy titles and versions, search. |
| `core_golden` | Compares the core with what the TV app makes of the same lists. |
| `home` | LectusPlay Home, the server for a house, with the app for browsers in it. |
| `pack` | Makes the files of a release. |
| `tools` | The container with the Linux build tools. |

`f.sh` runs Flutter and `core/cargo.sh` runs Rust, both from `.toolchain`. `t.sh NAME test` runs the tests in a copy of its own; they need `r.sh lectusplay/rust cargo build --release` first. After a change to `lectusplay/rust/src/api`: `r.sh lectusplay flutter_rust_bridge_codegen generate`.

`build.sh linux` and `build.sh android` make the packaged app inside the build image. `lectusplay/rust_builder` (flutter_rust_bridge's own Cargokit) builds the Rust part for each platform during a Flutter build. On a Mac, `apple.sh macos` and `apple.sh ios` do the same with Xcode, Flutter and Rust from rustup; CocoaPods is not needed, the core goes in as a framework (`rust_builder/darwin`). Windows needs a Windows computer and `flutter build windows`.

The version stands in `lectusplay/pubspec.yaml` only.

The screens never talk to a service themselves: `lib/data.dart` says what they can ask for. `lib/real.dart` answers from the core. `lib/demo.dart` has sample titles, for the tests and with `--dart-define=DEMO=true`.

The player is an `Engine` (`lib/engine.dart`); [docs/player.md](../docs/player.md) says why there are several. `lib/engines/steady.dart` does what every one needs: one connection at a time, opening again after a break, waiting when the service still counts the last screen, and one sentence when nothing helps. Under it are `mpv.dart` (libmpv, for computers, iPhone and iPad) and `media3.dart` with `android/.../player/*.kt` (Media3, for Android, which decodes only what the phone can).

- libmpv for Linux is ours: `tools/libmpv/build.sh` makes it, LGPL and with one line of FFmpeg changed, and `build.sh linux` calls it once. Linux must not use the system's: many are GPL, and two in one process crash.
- `lectusplay/packages/media_kit_video` is media_kit's own with its Linux part changed, so that the graphics card draws the picture. After an update of media_kit, compare `linux/video_output.cc` and `linux/texture_gl.cc`.
- Android tests: `./gradlew :app:testSiteDebugUnitTest` in `lectusplay/android`, inside the build image.
