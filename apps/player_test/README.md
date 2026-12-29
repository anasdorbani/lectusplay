# Player test

Can one Flutter player, media_kit (libmpv), play everything LectusPlay needs? 28 Dec 2026.

**Linux: yes. Android on the Fire TV: no, not with one setting. iPhone, Mac, Windows: not run.**
Advice: go with changes. media_kit on computers (and iPhone/Mac once tried on real ones); Media3 on Android, as the TV app already does, behind one small Dart interface.

## Run it again

    ./run.sh linux
    ./run.sh android [adb device]     # refuses if the device is on, as somebody may be using it (FORCE=1 to insist)
    CONFIG='{"only":"HEVC","vo":"gpu","hwdec":"mediacodec","set":{"ao":"null"}}' SKIP_BUILD=1 ./run.sh android

Needs the `lectusplay-build` image (`docker build -t lectusplay-build ../tools`) and `.toolchain`. Films are made by `server/make_media.sh` (12 s, invented) and served by `server/server.py`. Results land in `results/`.
The app reads the second from squares drawn in the picture, so a damaged picture fails. On Linux the sound is recorded and its tone checked.

## Results

| | Linux (software decoding) | Fire TV, 32-bit, Android 11, sound switched off (`ao=null`) |
|---|---|---|
| Live TS, H.264 + AAC / MP2 | pass, first picture 463 / 166 ms | pass, 2653 / 479 ms |
| HLS film | pass, 294 ms | pass, 359 ms |
| HLS live | pass, 293 ms | plays; the check failed when the test channel's clock restarted. Check since fixed, not run again here |
| MKV + AC3 / E-AC3 / DTS / TrueHD 5.1 | pass, 6 channels | pass, 6 channels, 306-359 ms |
| HEVC 10-bit 1080p | pass | **default: damaged picture, no error.** `vo=gpu, hwdec=mediacodec`: pass |
| HEVC 10-bit 4K | pass, 0 dropped | **default: 31-81 frames dropped, first picture 3.5-4.2 s. gpu+mediacodec: stops.** `mediacodec_embed`: 0 dropped, 739 ms, picture not checked |
| 720p with `mediacodec_embed` | - | **wrong: picture fills two thirds, the rest is green** |
| Seek (to 8 s) | pass, 47-417 ms | pass, 54-204 ms (H.264) |
| 2nd language, SRT, ASS as plain text | pass, 82 ms to switch | pass, 244 ms |
| Channel hangs up / goes silent, app opens it again | pass, stopped 0.3 / 4.0 s (the watchdog's wait) | pass / two connections at once for a moment; `stop()` first, since added, not run again here |
| One connection when zapping | pass, 173-426 ms | pass, 308-411 ms |
| Memory | 0.5 GB, 1.4 GB in 4K | highest PSS 374 MB |

Audible sound on the Fire TV is **not tested**: the television was in standby, and then a bare AudioTrack and Android's MediaPlayer stood still too. Decoding was checked, hearing was not.

App size (release, "full" libraries): armeabi-v7a 28.0 MB, arm64-v8a 31.4 MB, x86_64 36.3 MB. Linux 22 MB, plus the system's libmpv.

## Versions and licences

media_kit main `16ea5564266ae7e6a53df62c6cff4ba69e9288d9` (23 Nov 2026), Flutter 3.50.4. `packages/` holds copies of its four library packages, changed only to download other builds: the default ones have no TrueHD decoder on any platform, nor PGS subtitles on Android and Windows.

| | Build | Licence, and how we know |
|---|---|---|
| Android | libmpv-android-video-build v1.1.11 `full` (mpv 0.36-549, FFmpeg 6.0) | LGPL 3: in the file `--disable-gpl --enable-version3`, "LGPL version 3 or later", `-Dgpl=false` |
| iPhone, Mac | libmpv-darwin-build v0.7.3 `full` (mpv 0.36.0, FFmpeg 6.0) | LGPL 3: Avcodec says "LGPL version 3 or later"; mpv is built with `-Dgpl=false` (build script) |
| Windows | libmpv-win32-video-cmake 20261123 (mpv 0.42, FFmpeg 9.1) | LGPL 3 by its build script at that commit: `--disable-gpl --disable-nonfree`, `-Dgpl=false`; no GPL-only part found in the DLL. media_kit's own choice, 20241021, is the same, and has `-Dgpl=false` in the DLL. So the claim that it is GPL is wrong for these |
| Linux | the system's libmpv (Debian: mpv 0.35.1, FFmpeg 5.1.9) | Debian builds these as GPL. An app that ships its own needs an LGPL build |

Never use the `encoders-gpl` builds.

## Things the app must do

- Not treat `player.stream.error` as the end: a failed try at hardware decoding is reported there while software plays on.
- Watch the clock itself and open a silent channel again; call `stop()` and wait before `open()`.
- HLS opens two connections; `http_multiple=0` in `demuxer-lavf-o` makes it one.
- Not use `player.screenshot()` on 32-bit ARM: it throws (media_kit reads `size_t` as 64 bits).
- Subtitles drawn by mpv (`libass: true`) came out cut off on Linux, so ASS styling is unsolved.

## Not tested

iPhone, Mac, Windows (nothing built; the swapped libraries there have never been compiled). Sound on Android. Any Android phone or 64-bit device. The emulator (no KVM in that session). Hardware decoding on Linux. HDR, interlaced video, https, PGS and DVB subtitles, hours of playing, fvp.
