# Helping with LectusPlay

Thank you. Small, clear changes are the easiest to take in. For something larger, open an [issue](https://github.com/anasdorbani/lectusplay/issues) first, so that nobody works in vain.

## What fits

- The rules for how it looks and behaves are in [DESIGN.md](DESIGN.md). Icons before words, one line instead of a paragraph, simple words.
- The code is small and plain. A new thing goes into its own file and brings a test that needs no clicks.
- LectusPlay plays what people already have. Please don't add or suggest services, playlists or logins, and don't put real ones into an issue or a test. Nothing that breaks a copy protection is taken in, and no source whose own terms don't allow it. The [terms of use](docs/terms.md) are the rule.
- Pictures and tests use invented titles, or old films from the public domain ([credits](tests/art/CREDITS.md)).

## Where things are

| Folder | What it is | Language |
|---|---|---|
| `app` | The TV app | Java |
| `apps/lectusplay` | The app for phones, tablets and computers | Flutter |
| `apps/core` | Its shared part: logins, lists, guide, search | Rust |
| `apps/home` | LectusPlay Home, the server for a house. `apps/lectusplay`, built for the web, is its app in a browser | Rust |
| `apps/design` | The drawings of every page | Python |
| `site` | The website | HTML, CSS, JavaScript |
| `docs` | The guide, [how devices talk to Home](docs/home.md), and [the player](docs/player.md) | |
| `tests` | A pretend TV service with made-up channels, and the web tests | Python |

## Build and test

**The TV app** needs JDK 17, Gradle 8.9, the Android SDK (platform 34), Python and ffmpeg:

```bash
gradle assembleRelease
python3 tests/fake_tv.py &
gradle testDebugUnitTest lintDebug
```

A build is signed with the debug key of your computer. A TV takes an update only with the same key, so a build of your own does not go over the published one.

Pictures of its screens land in `app/build/sim`. To try it by hand, use an emulator; the top of `tests/fake_tv.py` says how to sign in to the pretend service.

**The app for the others** needs Flutter and Rust:

```bash
cd apps/lectusplay
(cd rust && cargo build --release)
flutter pub get
flutter analyze && flutter test
flutter run
```

Its pictures land in `apps/lectusplay/build/look`. [apps/README.md](apps/README.md) has the details of each system.

**Music that is heard** has two tests with the real Home, `tests/sound_android.py` (an emulator) and `tests/sound_linux.py` (records the loudspeaker). Both play with `test/sound/sound_try.dart` in place of the app, and the top of each file says how to run it. Run them in a container without a network, or they may find the Home of your household. Build the small app first, `linux` or `apk`; from the emulator Home is at `10.0.2.2` in place of `127.0.0.1`:

```bash
flutter build linux --debug -t test/sound/sound_try.dart --dart-define=SONGS=WORK/files/music \
  --dart-define=HOME_AT=http://127.0.0.1:18444 --dart-define=LOGIN="$(base64 -w0 login.json)"
```

`login.json` is somebody to set Home up with: `name`, `salt`, `rounds` and `stored`, as `POST /v1/setup` in [docs/home.md](docs/home.md) has them.

**The buttons of headphones while a film plays** have `tests/film_keys.py`, in the same kind of container, with the app of `test/sound/film_try.dart`.

**The core and Home** need only Rust: `cargo test --release` in `apps/core` and in `apps/home`.

**The website** needs only Python. This makes it from `site/src` and the Markdown files, and checks every link:

```bash
python3 site/make.py
```

`python3 tests/site_test.py` and `python3 tests/site_front_test.py` look at it in a browser (need Playwright and Pillow). `python3 docs/pictures/make.py` takes new pictures of the apps from their tests.

## Send it

Open a pull request with what changed and why, and a picture if people can see it. The same tests run there. Your code goes under the [MIT licence](LICENSE) of the project.
