# Making a release

GitHub builds everything: `.github/workflows/release.yml`. `check.yml` runs the quick tests on every push.

1. `apps/pack/bump.sh 0.1.0` gives every app the same version. The entries in the stores get it too. In `CHANGELOG.md` its part begins with `## 0.1.0`; the apps show the first lines of it.
2. Try: on GitHub under Actions, release, "Run workflow". It builds all files and publishes nothing; they are at the end of the run's page, as `release`.
3. Publish: `git tag v0.1.0 && git push origin v0.1.0`. The release appears when every file is there, never half.

## Keys

Secrets of the repository (Settings, Secrets and variables, Actions). Without them the Android files get a debug key, which is fine for trying; a tag then stops at once.

| Secret | What |
| --- | --- |
| `TV_KEYSTORE_B64` | the keystore that signed the TV app so far, as `base64 -w0 FILE`. Any other key would lock everybody out of updates, so the build compares the signature |
| `TV_KEYSTORE_PASS`, `TV_KEY_ALIAS`, `TV_KEY_PASS` | its password, the name of the key, the key's password |
| `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASS`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASS` | the same for the phone app, which has a key of its own. Its fingerprint stands in `apk.sh` too |

Keep both keystores somewhere safe outside GitHub too: secrets cannot be read back.

The Mac app is signed "ad hoc" and the Windows installer not at all, so both systems ask once. The place for an Apple Developer ID is marked in `mac.sh`.

## The scripts

| Script | Makes |
| --- | --- |
| `tools.sh` | fetches Flutter, Java, Gradle, Rust and the rest, in fixed versions with checksums. After changing a version here, change it for the local `.toolchain` too |
| `apk.sh tv`, `apk.sh android`, `apk.sh play` | the two Android apps, and the bundle for Google Play |
| `apk.sh wear`, `apk.sh wear-play` | the app for watches with Wear OS (`apps/wear`), signed with the key of the phone app, and its bundle for Google Play |
| `core.sh TARGET` | the shared core for one kind of processor, so that all are built at the same time |
| `ffmpeg.sh` | installs ffmpeg for the tests, from packages that were kept |
| `part.py tv 2/4`, `part.py app 1/5` | which tests one of several computers runs |
| `linux.sh` | AppImage and .deb, after `apps/build.sh linux` |
| `mac.sh macos`, `mac.sh ios` | the .dmg and the unsigned .ipa, after `apps/apple.sh` |
| `windows.sh`, `lectusplay.iss` | the installer, which it also tries out |
| `web.sh` | the web app that LectusPlay Home gives to browsers, `apps/home/web.pack`. Before `home.sh` and `core.sh`, which take it in |
| `home.sh`, `image.sh` | LectusPlay Home, and its Docker image |
| `roku.sh` | the app for Roku (.zip), for its developer mode, `docs/guide/roku.md` |
| `appletv.sh` | the app for Apple TV, unsigned, on a Mac, `docs/guide/apple-tv.md` |
| `screens.sh` | the frame for the TVs of LG (.ipk) and Samsung (.wgt, unsigned), `docs/screens.md`. In a release since the one after 0.3.0 |
| `musl.sh` | the C compiler that `home.sh` and the Docker image need for Linux |
| `window.sh` | tries how the window of the Mac app opens, on a Mac |
| `buttons.sh` | presses real media keys while the Mac app says that it plays a film, on a Mac that nobody uses |
| `bump.sh 0.6.0` | gives every app the same new version |
| `version.sh`, `notes.sh` | the version, and the text of the release |

Files land in `out/`.

## Side by side

Both workflows split the work over many computers of GitHub, which costs nothing for a public repository (at most 20 at once, 5 of them Macs):

- `check.yml`: the web app in Chrome in parts, the app for LG and Samsung in six, the tests of the TV app in four parts and those of the phone and computer app in five, dealt out by `part.py`. A new test finds its part by itself.
- `release.yml`: first the shared core, one job for each kind of processor, then every app, which takes the finished core (`LECTUSPLAY_CORE`). The web app is made before that, since the core of a computer has it inside. A core whose code did not change comes from the cache.
- Flutter, the packages, Gradle's libraries and the pretend films are kept between runs. All of them can be deleted at any time (Actions, Caches); the next run makes them again.

## Where the player (libmpv) comes from

| System | Source | Licence |
| --- | --- | --- |
| Linux | our own build from the sources, `apps/tools/libmpv/build.sh`; GitHub keeps it until that folder changes | LGPL 3 |
| Mac, iPhone | media-kit's libmpv-darwin-build v0.7.3, Swift packages with checksums | LGPL 3 |
| Windows | media-kit's libmpv-win32-video-cmake 20261123, checked by `windows.sh` | LGPL 3 |
| Android | none, it plays with Media3 | |

Only the Linux one has our change to seeking (the old connection closes before the new one opens).
