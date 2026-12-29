# The player: what it is made of, and why

One small Dart interface (`apps/lectusplay/lib/engine.dart`), with the player that suits each system behind it. We measured that before building it, in December 2026.

| Where | Player | Why |
|---|---|---|
| Fire TV, Android TV, Android phones | Media3 | libmpv on a Fire TV damaged 10-bit HEVC or dropped 31 to 81 frames in 4K, depending on its settings; Media3 plays both |
| Windows, Mac, Linux, iPhone, iPad | media_kit with libmpv | played every kind of stream we tried on Linux: live TS, HLS, MKV with AC-3, E-AC-3, DTS and TrueHD, HEVC in 4K |
| A browser | what the browser has, with help from Home | see [Home](home.md) |

## What the app has to do itself

- `player.stream.error` is not the end: a failed try at hardware decoding is reported there while software plays on.
- Watch the clock and open a silent channel again. Call `stop()` and wait before `open()`: most services allow one connection.
- HLS opens two connections; `http_multiple=0` in `demuxer-lavf-o` makes it one.
- Never `player.screenshot()` on 32-bit ARM: it throws.

## Licences of libmpv

media_kit's usual libraries have no TrueHD, and no PGS subtitles on Windows. `apps/lectusplay/packages` holds its library packages, changed only to fetch these builds:

| | Build | Licence, and how we know |
|---|---|---|
| iPhone, Mac | libmpv-darwin-build v0.7.3 `full` | LGPL 3: Avcodec says so, and mpv is built with `-Dgpl=false` |
| Windows | libmpv-win32-video-cmake 20261123 | LGPL 3 by its build script: `--disable-gpl --disable-nonfree`, `-Dgpl=false` |
| Linux | our own, `apps/tools/libmpv/build.sh` | LGPL 3 |

Never use the `encoders-gpl` builds.
