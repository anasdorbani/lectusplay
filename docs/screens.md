# More screens: LG, Samsung, Apple TV, Roku

One light app for the TVs of LG and Samsung exists: `apps/screens/web`. Apple TV (`apps/appletv`) and Roku (`apps/roku`) have apps of their own, too; for them this page says what they need. Read from the makers' pages on 31 December 2026 (links at the end). No TV of any of them was here: what was only tried in browsers says so.

## How the app for LG and Samsung works

- **Home gives it itself, at `/tv/`.** So it is always as new as Home, talks only to the Home it came from, and needs nothing installed: in the browser of an LG or Samsung TV the address of Home is enough (`/` leads there).
- **What is installed is a frame** (`apps/screens/shell`): it finds Home, keeps the token, and shows `/tv/` inside. It hands the token over only after Home has proven to be the right one, as every device does ([home.md](home.md), "Away from home"). In a frame the page shows nothing unless an installed app is around it.
- It looks for Home by itself only when the TV tells its own address; otherwise the address is typed.
- **Away from home.** Home tells the page its addresses (`/v1/wait` with `at`), and the page tells the frame, which keeps them only from a Home that has proven itself. At the start it asks the one that was good last and then the others, 250 ms apart. What answers is opened and has to prove that it is Home; a stranger, or one that says nothing for 9 seconds, is left for the next. When Home stops answering while the app is open, the frame looks for it at the other addresses.
- Plain HTML, CSS and JavaScript for **Chromium 53**. `apps/screens/check.sh` finds everything that one does not know.
- Playing is done by the TV's own player. `tv.js` has a list for each maker and year; what is not in it Home changes. If the TV still fails, Home is asked again, first without the file as it is, then for H.264 with AAC in 1080p, which all of them play. DTS and TrueHD are always changed: a TV that cannot play them gives no error, only silence. Subtitles are drawn by the page, those made of pictures are painted in by Home.
- **Live TV** comes from `/v1/live` ([home.md](home.md), "Channels ready made"): Home puts names, order, hidden channels and limits on the lists, as an old TV would take seconds for it. Channels play with a ticket of the kind `own` ([home.md](home.md), "Other screens"), also away from home by an address of one's own.
- **Music** goes on while somebody looks around, by one `<audio>`; the keys for playing are for it then, and a movie or a channel ends it. Loudness by `NormalizationGain`, down only. Between two songs there is a short gap: some of these TVs have only one player. **Photos**: folders, the newest first, then one after the other, by themselves with Play. Both stand in the menu only when there are any.
- **The daily minutes and the evening** ([home.md](home.md), "Channels ready made"): the page only says whether something plays, Home counts. Five minutes before the end it says so; then it stops and shows who can go on: somebody else, or the same person with 30 minutes more by the admin's PIN. Films, channels and music count alike.
- Holding OK on an episode opens its page, a press plays it.
- Not there yet: books and audiobooks, playlists and the words of songs, profiles made on the TV; of live TV what was on before, recording, channels for adults, and hiding or ordering channels (done on another device, it counts here too).

## Which engine a TV has

| Year | LG | Chromium | Samsung | Chromium |
|---|---|---|---|---|
| 2026 | webOS 26 | 132 | Tizen 10.0 | 130 |
| 2025 | webOS 25 | 120 | Tizen 9.0 | 120 |
| 2024 | webOS 24 | 108 | Tizen 8.0 | 108 |
| 2023 | webOS 23 | 94 | Tizen 7.0 | 94 |
| 2022 | webOS 22 | 87 | Tizen 6.5 | 85 |
| 2021 | webOS 6 | 79 | Tizen 6.0 | 76 |
| 2020 | webOS 5 | 68 | Tizen 5.5 | 69 |
| 2018, 2019 | webOS 4 | **53** | Tizen 4.0, 5.0 | 56, 63 |

The last six years begin at 68. 53 costs little more and takes in the TVs of 2018 and 2019 as well. Some older LGs got a newer webOS since.

## What each needs

| | LG webOS | Samsung Tizen | Apple TV | Roku |
|---|---|---|---|---|
| The app is | a web page in a package (.ipk) | a web page in a package (.wgt) | its own app in Swift with AVPlayer | its own app in BrightScript and SceneGraph; no web pages |
| Can use from here | `apps/screens` | `apps/screens` | the calls of Home, the core in Rust, `apps/home/src/away` | only the calls of Home |
| Built here, without an account | yes, `apps/pack/screens.sh` | yes, but unsigned: no TV takes it so | needs Xcode on a Mac | a zip, but nothing here can run it |
| Tried here, without a TV | in browsers as old as the TVs | in browsers as old as the TVs | in the simulator, on a Mac | no: there is no simulator of Roku's own |
| Formats | HEVC, H.264, VP9, AV1 since 2020, AC-3, E-AC-3, no DTS on most | the same, no DTS (2018 to 2021 say so), no Dolby Vision | H.264, HEVC over HLS; no mkv | H.264, HEVC over HLS or mp4 |

## What only the owner can give

| | To try it on a TV | To have it in the store |
|---|---|---|
| **LG** | A free account of LG's developer site, the app "Developer Mode" on the TV, and its key. The session ends after a while and has to be made longer, otherwise the app is gone. | An account of the Seller Lounge, possible as a person. LG checks the app; it wants a list of own checks and a document of every screen. No cost was found on its pages. |
| **Samsung** | A Samsung account for the certificate, with the number (DUID) of the TV in it. On the TV: Apps, type 12345, developer mode on, with the address of this computer. | A seller account. Without a contract as a partner the store takes apps only for the United States. |
| **Apple TV** | A Mac with Xcode, an Apple TV, an Apple account. Free: the app runs for 7 days, then it has to be put there again. | Apple's Developer Program, 99 USD a year; TestFlight comes with it. |
| **Roku** | A Roku account in the developer program and a Roku with developer mode on (a series of keys on the remote); then the zip is sent to it from a browser. | The same account; Roku checks the app. For trying: a beta app, up to 20 people for 120 days. |

The easiest first step is an LG or Samsung TV with its browser: open the address of Home, nothing else is needed. That answers most of what is still open below.

## Tested, and what only a TV can tell

`tests/screens_test.py` drives the app with the keys of a remote against the real Home: joining, PIN, Home, movies, search, a title, playing, subtitles, sounds, continuing, seasons, the next episode, being let go. With `--frame` it tests the packed frame: typing the address, joining, coming in again after the proof, another Home at the same address, a website that puts the app in a frame.

Six more, each with invented channels, shows and people:
- `tests/screens_live_test.py`: groups, hidden and renamed channels, a child, numbers, favourites, the guide, playing, channel up and down.
- `tests/screens_play_test.py`: subtitles made of pictures, versions, small pictures while looking for a place, skipping the intro, the next episode at the credits.
- `tests/screens_depth_test.py`: marks with their places, awards, a person, an episode with only its own words.
- `tests/screens_music_test.py`: artists, albums, songs one after the other, one that Home has to make, favourites, folders of photos, photos one after the other.
- `tests/screens_time_test.py`: a minute that is counted, five minutes left, the end in the middle of a film, a channel and a song that do not begin, 30 minutes more by the PIN.
- `tests/screens_away_test.py`: the frame away from home, a stranger at the address of Home, a channel through a proxy with a lock, back at home, and who gets such a ticket.

`check.yml` runs all of them in the Chrome of today; the old browsers are tried by hand.

Only a TV can tell: whether its player takes each format as its maker writes, HDR, how fast the lists move, the pointer of LG's remote, the frame inside webOS and Tizen (an app there is a file, which the browsers here showed too), its own address for finding Home, and Back leaving the app.

## Read from

- LG: [engines](https://webostv.developer.lge.com/develop/specifications/web-api-and-web-engine), [formats](https://webostv.developer.lge.com/develop/specifications/video-audio-240) (a page for each year), [tools](https://webostv.developer.lge.com/develop/tools/cli-introduction), [Developer Mode](https://webostv.developer.lge.com/develop/getting-started/developer-mode-app), [the check](https://webostv.developer.lge.com/distribute/app-approval-process)
- Samsung: [engines](https://developer.samsung.com/smarttv/develop/specifications/web-engine-specifications.html), [formats](https://developer.samsung.com/smarttv/develop/specifications/media-specifications/2020-tv-video-specifications.html) (a page for each year), [certificates](https://developer.samsung.com/smarttv/develop/getting-started/setting-up-sdk/creating-certificates.html), [a TV for trying](https://developer.samsung.com/smarttv/develop/getting-started/using-sdk/tv-device.html), [partners](https://developer.samsung.com/tv-seller-office/guides/membership/becoming-partner.html)
- Apple: [accounts](https://developer.apple.com/support/compare-memberships/). Roku: [developer mode](https://developer.roku.com/docs/developer-program/getting-started/developer-setup.md), [publishing](https://developer.roku.com/docs/developer-program/publishing/channel-publishing-guide.md)
- The formats of Apple TV and Roku in the table are from general knowledge, not read again: look them up before starting.
