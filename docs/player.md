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

## Music

The queue is in Dart (`apps/lectusplay/lib/sound.dart`). A small player behind it gets the song and the next four, each with an address that is a ticket of Home, so nothing is asked between two songs.

| Where | Player | Shown outside the app by |
|---|---|---|
| Android | Media3, in a service that goes on with the screen off | the lock screen and the media keys |
| Linux | libmpv, a second one beside that of films | MPRIS, by the package `dbus` (MPL 2.0, used unchanged) |
| Windows | the same | mpv's own media controls. Not tried yet |
| iPhone, iPad, Mac | the same | the system's Now Playing (`Playing.swift`). Tried on a Mac with its media keys, not on an iPhone |
| A browser | two `<audio>`, a short silence between songs is possible | Media Session. Not tried yet |

Evenly loud: Home measures every song, and louder ones are lowered to -14 LUFS. Nothing is made louder.

## The buttons of headphones

`lib/keys.dart` has one line to the system for films, shows, channels and music. Who began last has it, and gives it back afterwards. The player's page and live TV say what a button does there; a film without a next one moves 10 seconds. The table above says who shows it on each system; on the TV app it is `Headset.java`. `tests/film_keys.py` presses the buttons as Linux and Android send them, `apps/pack/buttons.sh` those of a Mac.

## Licences of libmpv

media_kit's usual libraries have no TrueHD, and no PGS subtitles on Windows. `apps/lectusplay/packages` holds its library packages, changed only to fetch these builds:

| | Build | Licence, and how we know |
|---|---|---|
| iPhone, Mac | libmpv-darwin-build v0.7.3 `full` | LGPL 3: Avcodec says so, and mpv is built with `-Dgpl=false` |
| Windows | libmpv-win32-video-cmake 20261123 | LGPL 3 by its build script: `--disable-gpl --disable-nonfree`, `-Dgpl=false` |
| Linux | our own, `apps/tools/libmpv/build.sh` | LGPL 3 |

Never use the `encoders-gpl` builds.
