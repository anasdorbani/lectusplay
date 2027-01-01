<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="design/brand/lectusplay-logo-light.svg"><img src="design/brand/lectusplay-logo-dark.svg" alt="LectusPlay" width="340"></picture></p>

<p align="center"><b>Your own movies, anywhere you are.</b><br>A computer at home becomes your private cloud, and LectusPlay plays your films, shows and music from it on every screen you own. Your TV service, playlist, Jellyfin or Emby server stand beside them.<br>On Fire TV, Android, Windows, Mac and Linux, in your browser, and later on iPhone. Free, and nothing to sign up for.</p>

<p align="center"><a href="https://anasdorbani.github.io/lectusplay/"><b>Website</b></a>, <a href="https://anasdorbani.github.io/lectusplay/download.html"><b>download</b></a>, <a href="docs/guide.md"><b>how to use it</b></a>, <a href="FEATURES.md"><b>every feature</b></a>, <a href="CHANGELOG.md"><b>what changed</b></a></p>

![LectusPlay on a TV, a laptop and a phone](site/pictures/devices.webp)

**LectusPlay brings no channels, films, addresses or logins.** It plays what you already have. The films in these pictures are [old ones from the public domain](tests/art/CREDITS.md).

- **Your films and shows** with posters and stories, listed once each, with every language and quality inside. What a device cannot play is converted on the way.
- **Take them along** on a phone, tablet or computer, and watch without internet.
- **Music, photos, books and podcasts** on phones, tablets, computers and in the browser.
- **Live TV** with a guide, past programmes, 2 or 4 channels at once, and recording on your server.
- **One player on every device.** It skips intros, starts the next episode and changes the version in the middle of a film.
- **Everybody at home** has their own lists and places, and an admin chooses what each one sees and for how long.
- **An app or your browser, as you like.** Install it, or run [LectusPlay Home](apps/home/README.md) on a computer and open it in any browser at home. Both are the same LectusPlay.
- **Your devices stay together** through that small server, or through any device of yours. Or each one works alone.

| | |
|---|---|
| ![The guide](site/pictures/desk-guide.webp) | ![A film with its versions](site/pictures/desk-film.webp) |
| ![The player](site/pictures/desk-player.webp) | ![What the admin sets for a person](site/pictures/desk-admin.webp) |

## Download

| For | File |
|---|---|
| Fire TV, Android TV | [LectusPlay-TV.apk](https://github.com/anasdorbani/lectusplay/releases/latest/download/LectusPlay-TV.apk) |
| Android phone or tablet | [LectusPlay-Android.apk](https://github.com/anasdorbani/lectusplay/releases/latest/download/LectusPlay-Android.apk) |
| Windows | [LectusPlay-Windows.exe](https://github.com/anasdorbani/lectusplay/releases/latest/download/LectusPlay-Windows.exe) |
| Mac | [LectusPlay-Mac.dmg](https://github.com/anasdorbani/lectusplay/releases/latest/download/LectusPlay-Mac.dmg) |
| Linux | [LectusPlay-Linux.AppImage](https://github.com/anasdorbani/lectusplay/releases/latest/download/LectusPlay-Linux.AppImage) |
| iPhone, iPad | Later, through TestFlight and the App Store |
| In your browser, and for all your devices | LectusPlay Home: `docker run -d --name lectusplay-home --network host --restart unless-stopped -v lectusplay-home:/data ghcr.io/anasdorbani/lectusplay-home`, or [as a program](https://anasdorbani.github.io/lectusplay/download.html#program) |

Then open `http://localhost:18333`, create your account, add your TV service, and watch. The [download page](https://anasdorbani.github.io/lectusplay/download.html) has the steps for each, such as the first opening on a Mac and the Downloader app on a Fire TV.

## Build it, or help

[CONTRIBUTING.md](CONTRIBUTING.md) says what is where, and how to build and test. The rules for how it looks are in [DESIGN.md](DESIGN.md). Something unsafe? [SECURITY.md](SECURITY.md).

## Where your data is kept

On your device, in the app's own storage, and on LectusPlay Home if you have one. Your account is only there too: we have no server.

- Logins and keys are not encrypted. A backup file holds them too, and so do the copies that LectusPlay Home makes of its data. Keep them private.
- Removing the app removes everything it kept, recordings on a TV too.
- What leaves the device: requests to your own service, titles looked up at the sources below, subtitles you ask for, a question to GitHub about new versions, and, if you sign in to Trakt, Simkl or MDBList, what you watch and how you rate it.

## Licences and sources

LectusPlay's own code is under the [MIT licence](LICENSE).

The built TV app also contains the FFmpeg audio decoder by the Jellyfin project, which is under [GPL 3.0](docs/licences/ffmpeg-decoder-GPL-3.0.txt). It is not in this repository: the build downloads it. Whoever passes on the built app has to follow GPL 3.0 for it as a whole.

- Playback: AndroidX Media3 (Apache 2.0) on Android and TV; mpv and FFmpeg (LGPL 2.1) on computers, iPhone and iPad. In a browser: hls.js and mpegts.js (Apache 2.0). Network on the TV: OkHttp (Apache 2.0).
- The Docker image of LectusPlay Home contains the FFmpeg of the Jellyfin project under the [GPL 3.0](docs/licences/ffmpeg-decoder-GPL-3.0.txt), unchanged and as a program of its own. Its licence and the address of its source, and those of everything that came with it, are in the image under `/licences`.
- Letters: Schibsted Grotesk (SIL Open Font License 1.1). Most icons: Lucide (ISC licence).
- Suggestions, marks and critics' words: Wikidata (CC0), Wikipedia (CC BY-SA 4.0) and TVmaze (CC BY-SA 4.0). Pictures without a key: Wikimedia Commons and TVmaze.
- Subtitles without a key: the public OpenSubtitles and Cinemeta add-ons run by Stremio. They receive the name of the title, or its IMDb number and the episode.
- Badges and pictures in sport: TheSportsDB. It receives the name of a team.
- Scores, and the badges beside them: the public scoreboard of ESPN. It is not a documented service and may end one day; then the events stand there without scores. It receives the name of a sport. The list of teams and their badges that the apps carry was made from it (`apps/pack/teams.py`).
- Names and badges of teams and competitions belong to their owners and only show who plays.
- With your own keys: TMDB, OMDb, Trakt, Simkl, MDBList, OpenSubtitles and SubDL, each under its own terms. This product uses the TMDB API but is not endorsed or certified by TMDB.
- Logos of streaming services belong to their owners and only name the category in your own list. They come from Simple Icons, Wikimedia Commons, Iconify and the services' own app icons.
- Logos of Rotten Tomatoes, IMDb, Metacritic, TMDB, Trakt and TVmaze belong to their owners and only show where a mark comes from. They come from Wikimedia Commons, except Trakt's (Simple Icons) and TVmaze's (its own website).

LectusPlay is not made by or connected to Amazon, Apple, Google, Microsoft, Jellyfin or Emby.

## The name

*Lectus* is Latin for couch. On the TV the package is called `dev.couch.browser`, a name that can never change: only then an update keeps everything you saved. The logo is a sofa whose back is a screen; its files are in `design/brand`.
