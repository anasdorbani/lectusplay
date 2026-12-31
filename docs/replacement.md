# From Jellyfin or Emby to LectusPlay

What a home with Jellyfin or Emby has, what LectusPlay 0.3.0 had when this began (read in its code, 31 December 2026), and what is built for it. A row is done when "Now" says where it was tested.

"J" is Jellyfin 12, "E" is Emby 4.10. "paid" is Emby Premiere, "plug-in" is a Jellyfin plug-in. How it is built stands in [library.md](library.md).

## 1. The library

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Several folders: films, shows, mixed | Yes | Yes | One `--films` folder, mixed | Any number of folders, each with its kind, added in the app | Added, changed and shared in the app. Tested with the real Home from the app on Linux and in pictures of every size |
| Names of files and folders | Yes | Yes | Yes, `folder.rs`, in many languages | Provider numbers in names, several episodes in a file, dates | Tested in the library, also absolute numbers |
| Sees new files by itself | Yes | Yes | Looks again when asked, at most once a minute | Watches the folders, and a full look at night | Tested with the real program: a new film came into an open browser in about 25 s |
| A second look at a large library | Minutes to days, a known complaint | Yes | Reads every name again, nothing is kept | Only what changed; the index is kept | 50,000 made-up files: 0.2 to 1.1 s on the owner's computer |
| Moved or renamed files keep their history | No | No | No, the number is made of the path | The file is known again by size, time and place on the disk | Tested in the library |
| NFO files | Yes | Yes | No | Read, and written when the owner wants it | Read: seen on TV and phone (emulators), computer (Linux), browser. Written: tested in the library, switched on in the settings of the library |
| Pictures beside the films | Yes | Yes | In a folder of this computer; Home does not give them out | All common names, also backdrops, logos and pictures of episodes | Seen on TV and phone (emulators), computer (Linux), browser |
| Stories, cast, genres, ages, ratings from outside | TMDB, OMDb | TMDB, TVDB | For a title that is opened: Wikipedia, TVmaze, TMDB with a key | Kept for the whole library, without a key and with one | Without a key: seen on TV (emulator) and computer (Linux), minutes late for films with only a name. TMDB: only against a stand-in |
| Pictures from outside | Yes | Yes | No posters for own films | Without a key TVmaze and Wikimedia; with one TMDB | Without a key: seen on TV (emulator) and computer (Linux); newer films rarely have one. TMDB: only against a stand-in |
| In the owner's language | Yes | Yes | No | Yes | |
| Putting a wrong match right | Yes | Yes | No | Search, choose, or "none of these" | A page on the TV and in the apps, only for titles Home is not sure of. Tested with the real Home from the app on Linux and in pictures of every size. A title it was sure of cannot be matched anew yet |
| Changing names, stories, pictures by hand | Yes | Yes | No | Yes; what was changed stays | In the apps, with a choice of pictures. Tested with the real Home from the app on Linux and in pictures of every size |
| Collections, by themselves and by hand | plug-in, by hand | Yes | No | Both | By themselves: a page on the TV and in the apps. By hand: only in the calls of Home, no page yet |
| Versions: 4K, languages | Yes | Yes | Yes, by name | From what is really in the file | On the page of a film, joined or taken apart by hand: tested with the real Home |
| Editions: Director's cut | Yes | Yes | A label | Editions beside versions | In the same choice: tested |
| Extras and trailers beside a film | Yes | Yes | Left out | On the title's page | On the title's page: tested with the real Home |
| Home videos | Yes | Yes | As films, by file name | A kind of folder of its own, never looked up outside | A kind of folder: tested in the library |
| Theme music | Yes | Yes | No | Plays softly on a title's page when it is there, off at first | Home gives it out: tested. No app plays it yet |
| A short film before the film | plug-in | paid | No | From a folder the owner names, off at first | Home names them: tested. No app plays them yet |
| What is in a file: sizes, sounds, subtitles | Yes | Yes | When a browser plays it | Kept for every file | Tested in the library |
| Who may see which folder | Yes | Yes | The folder of Home is one service | For each folder and each person | Tested in the browser with a child, and in the tests of TV, phone and computer apps |
| Highest age | Yes | Yes | For services with ages | From the library's own ages, at the server | Tested in the browser with a child, and in the tests of TV, phone and computer apps |

## 2. Moving over

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| People |  |  | No | From Jellyfin and Emby with an admin's login | In the app, with their limits, tested against a stand-in of Jellyfin |
| What was seen, places, when |  |  | Two ways for one person at a time, live from the server | Once for everybody, again without doubles | In the app, the whole way against a stand-in of Jellyfin, a second time without doubles. Emby and Plex only in parts |
| Favourites |  |  | No | Into My list | The same |
| Playlists | Yes | Yes | None | Playlists, and their import | Come over, tested against a stand-in; those of films have no page yet, those of songs have |
| Collections | Yes | Yes | None | Yes | The same |
| From Plex | | | No | With the address and a token of the owner's server | Home only: only parts, against a stand-in; the terms of Plex are not read yet |
| Libraries and their folders | | | No | Offers the same folders when Home can see them | |

## 3. Playing on every device

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| As it is, or only repacked | Yes | Yes | Apps as it is; browser with new sound | Repacked for what cannot open the file | Tested in Home, the app on Linux and the browser |
| Converting the picture | Yes | Yes | Never | Yes, HLS, also from the middle | In all apps. Played on Linux, in the browser and in the emulator of the TV |
| With the graphics chip | Yes | paid | No | VAAPI, QSV, NVENC, VideoToolbox, then the processor | Intel (QSV, VAAPI) on the owner's computer. NVIDIA, AMD and Mac not tried |
| Says why it does not work | An error number | Yes | | Tests itself, one plain sentence | Home only: tested |
| HDR to normal colours | Yes | paid | No | Yes | Home only: made HDR10 and HLG tests; no real Dolby Vision |
| Subtitles drawn into the picture | Yes | Yes | No | Only when the player cannot draw them | Home only: tested |
| Choosing a quality | Yes | Yes | Only for Jellyfin and Emby films | For own films too | In the player of all apps and the browser: tested with the real Home on Linux; not in the app for LG and Samsung |
| By the speed of the connection | At the start | At the start | No | At the start and while it plays | |
| Limits: how many, how large away from home | Yes | Yes | 12 sounds at once | Yes | Both are set in the app and hold in Home: tested through the name and the number of Tailscale and at home. Not tried from a real mobile network |
| Subtitles from outside, kept beside the film | plug-in | Yes | In the player of the TV; not kept | Kept on Home | One's own files are kept on Home: tested. What the TV finds itself stays on the TV |
| Chosen sound and subtitles stay for the next episode | Often lost | Yes | In the apps | The same on every device, for each person and show | |

## 4. Without a connection

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Films and episodes on phone, tablet, computer | Files only | paid | No | In the app, smaller ones made by Home | In the app for phones and computers, also without Home: tested with the real Home on Linux. Android (goes on behind other apps) compiles, iPhone and Mac are written; none of the three was tried on a device |
| New episodes by themselves | No | paid | No | The next few of a show; seen ones go | In the app: tested. They come while the app is open |
| Places go home later | No | paid | Records already wait for Home | The same way | In the app with Home, in the shared part with media servers: tested |

## 5. Recording and the timeline

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Recording on the server | Yes | paid | On the TV, a phone or a computer itself | On Home, from the channels of the TV services | In Home and all apps: a programme, a time on any channel, now. On the TV, phone, tablet, computer and in the browser it is one page, with what does not fit first. Home: tested from end to end against a made TV service. Apps: tested against stand-ins, on pictures of every size. With a real TV service and a real TV not tried |
| Whole series, only new ones | Yes | paid | No | Yes, with how many to keep | The same, with a page for its rules |
| Two at once, too few screens | Yes | paid | No | Says which one loses, and other times | The same. An app that watches on a screen Home needs is asked, once |
| Space | Partly | Partly | No | A limit, the oldest seen go first | The same, with a bar on the page; a really full disk not tried |
| Goes on after the connection breaks | Often not | ? | On the device | Yes, in one file, and says what is missing | The same, also after being killed twice |
| Adverts in recordings | Needs a plug-in | ? | No | Found as marks, with a button to skip | The same, in a made clip only |
| Into the library with proper names | Often wrong | Yes | No | Yes | The same. A recording plays from the page |
| Tuner at home (HDHomeRun) | Yes | paid | As a playlist link | Found by itself | The same, and found from the settings of the TV app; against a stand-in of the box |
| Pictures along the timeline | Yes | Yes | No | Yes | Home only: tested. The TV app has them, tested without a screen |
| Chapters | Yes | Yes | From the file in the apps | Kept by Home, with pictures | Home only: pictures tested. The TV app has them, tested without a screen |
| Skip intro and credits | plug-in | paid | By chapters, from a service, or marked by hand | Found by Home by itself | Home only: found in made episodes; real shows not tried |

## 6. Music, photos, books

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Albums, artists, songs, genres | Yes | Yes | No | Yes, from the tags in the files | Home and pages for phones, tablets and computers, with playlists, hearts, genres and what each person heard most: tested with the real Home |
| Songs without a connection | Yes | paid | No | Albums and playlists in the queue of the films | Phones, tablets and computers: taken along, played without Home, counted afterwards. Tested with the real Home on Linux only |
| Without gaps, evenly loud | Yes | Yes | No | Yes | Linux: recorded, no silence of 5 ms between songs. Android: only clocked. Windows, Mac, iPhone: not tried |
| Words of a song | Yes | paid | No | From files and tags | Home and a page that follows the song: tested |
| Plays on in the background | Yes | Yes | No | Yes | Android in an emulator, with the screen off and the media keys; Linux with the media keys. Windows, Mac, iPhone: not tried |
| Photos, by day and folder | Yes | Yes | No | Yes, with a slide show | Phones, tablets, computers, browser: tested with the real Home. The TV app has no page yet |
| Books and comics | Yes | ? | No | EPUB, PDF, CBZ | Phones, tablets, computers, browser: EPUB, CBZ and PDF with the place of each person, tested with the real Home |
| Audiobooks | Yes | Yes | No | With chapters, speed and a place for each person | Phones, tablets, computers, browser: tested with the real Home, also in several files, and the place of each person. The TV app has no page yet |
| Podcasts | ? | paid | No | By the address of their feed | By the address of their feed, or a list from another app. Fetched when somebody wants to hear one, kept on wish, nothing for adults for a child: tested with the real Home and made feeds. The TV app has no page yet |

## 7. Away from home

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| A private way | On your own | Emby Connect | Tailscale, by typing its address | A guided page that sees where it stands | A page for the admin that says the next step: tested against a stand-in of Tailscale; a real one was not tried |
| HTTPS | Yes | Yes | No | By Tailscale's certificate or a reverse proxy | Behind the real Caddy and nginx. Tailscale's and Traefik's way are only written down |
| Behind a reverse proxy | Yes | Yes | Refused: only home addresses are answered | A named address the admin allows, off at first | Behind the real Caddy and nginx, with false headers; switched on in the app. A browser needs an address without a path |
| Finds the right address by itself | No | Yes | A device knows only the address it joined with; to work away it has to leave and sign in again | A device keeps several addresses of the same Home (at home, Tailscale, a name of your own), learns new ones from Home, and uses the one that answers | All apps and the TV: tested with the real Home, also that a stranger at the same address never gets the key. Not tried on a real way from outside |

## 8. Together, and looking after it

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Watching together | Yes | No | No | Yes | Phones, tablets, computers, browser: two apps in one room with the real Home. The TV cannot join yet |
| Chromecast, AirPlay, DLNA | Yes, a plug-in for DLNA | Yes | To the TV app only | Yes | Chromecast and DLNA from the apps with the real Home, only against stand-ins of the screens. AirPlay hardly |
| Remote for another device | Yes | Yes | For the TV app | Any device to any other | For TVs and screens; not for a computer or a browser yet |
| Webhooks | plug-in | paid | No | Yes | In the app: tested with the real Home and a server that listens |
| Open, described API, keys | Yes | Yes | docs/home.md, no keys | Yes; also what apps for Jellyfin need | docs/api.yaml, with keys made in the app: tested. Apps for Jellyfin cannot be let in yet |
| Plug-ins | In the server itself | In the server itself | No | Small programs of their own that only get what they were allowed | Not begun |
| Who watches now, what was watched | Partly | paid | No | Yes | In the app: tested with the real Home |
| Backup and restore | Yes | paid | A copy of one file by hand | One press, by itself each week, and before each update | In the app: made, taken along, brought in and put back with the real Home; also killed 24 times in the middle |
| Going back after an update | No | ? | No | The copy made before the update can be put back | A copy is made before a new version starts, 0.3.0 reads it again; in the same list |
| More than 6 people | Yes | Yes | No | Yes | Home with 60; the apps with fourteen in pictures; the TV with ten and the real Home |
| Several admins | Yes | Yes | One | Yes | In the apps and on the TV: tested with the real Home. A TV from before knows only the first |
| Guests | A user | A user | No | A link to a film or a folder, for so long | Links to a film, for so many days: made in the app, opened in the browser, tested with the real Home |
| Log and state for the admin | Yes | Yes | No | Yes, in plain words | In the app: tested with the real Home |

## 9. More screens

What each needs, what can be done here and what only the owner can give: [screens.md](screens.md).

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| LG | Yes | Yes | No | App | Joining, who is watching, Home, movies, shows, titles, episodes, people, playing, continuing, search, live TV: tested with the keys of a remote in browsers, not on a TV. Home gives it at `/tv/`; the package (.ipk) is a frame around it. Music, photos and live TV away from home work there, too; no books yet |
| Samsung | Newer ones | Yes | No | App | The same app. The package has to be signed with the owner's Samsung account |
| Roku | Yes | Yes | No | App | Only what it needs is written down |
| Apple TV | Beta | Yes | No | App | Only what it needs is written down |
| Apps made for Jellyfin (Kodi, Xbox, ...) | Yes |  | No | Work with Home when the owner allows it | Home answers as Jellyfin does, tested with its own library for programs. The owner cannot switch it on yet |

## The same on every device

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Several TV services and playlists at once | Yes | Yes | On the TV together in the same lists; on phones, computers and in the browser only one at a time | Together everywhere, each switched on and off by itself | Together everywhere: `real_test.dart` |

## Everything in depth

What the page of a film has, with marks from several places and well-drawn details, for everything else too. Asked for by the owner. A mark is only shown when it really exists; none is made up or worked out in silence.

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Films: marks of several places, critics, reviews, people | One or two marks | One or two marks | Yes | Awards, facts and numbers beside it | The new page is in the TV app: seen in the emulator. Awards not yet |
| Shows | One mark | One mark | The same marks as films | Marks of each season as a line, so that one sees where it is good | On all: looked at in pictures of every size |
| Seasons | No | No | A list of episodes | A page of its own: story, marks, people, the best episodes | A page on the TV and in the apps: the same |
| Episodes | One mark | One mark | Picture, name, story | A page of its own: marks from TVmaze, TMDB, IMDb (OMDb key) and Trakt, guests, who wrote and directed it, pictures, reviews | A page on the TV and in the apps. All 1,061 episodes of ten shows have a mark without a key. TMDB, IMDb and Trakt only against stand-ins |
| People | Name, picture, story | Name, picture, story | Their films | Life, awards, best known for, what is here and what is not | A page on the TV and in the apps: looked at in pictures of every size |
| Channels and programmes | No | No | Story of the programme | A film or show on now gets the same marks and people | |
| Albums, books | No | No | None | Marks where open ones exist, people, story | |

## Live TV

What people expect of an app for TV channels, and what neither app here had. Jellyfin and Emby are servers first; "?" was not looked up.

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Hiding a single channel | ? | Yes, by unticking | Only a whole group, by the limits | Hold OK on a channel, Hide; all of them together in Settings, to bring back. For each person | On the TV and in the apps, each person for themselves: tested with the real Home, and with 30,000 channels |
| Renaming a channel | ? | ? | No | For the whole home; search finds the old name too | On the TV and in the apps: the same |
| Groups of one's own | ? | ? | Lists of one's own in My list, which can hold channels, but not in Live TV | In front of the groups of the service, in an order of one's own. For each person | The same |
| Matching a channel to its guide by hand | Yes | Yes | No, by the service's number or by the name | Choose from the guide's channels, the likeliest first. For the whole home | The same |
| Moving a channel's guide by some hours | ? | ? | No | In steps of half an hour, seen at once. For the whole home | The same |
| Newest or oldest episode first | ? | ? | Always the oldest first | A choice for each show and person | The same |

## Only the owner can give

What is ready up to that point, and waits for a decision, an account or a device.

| What | Why | Ready |
|---|---|---|
| A contact for Wikipedia and its sister sites | With a website or an address in its name a program may ask about 200 times a minute, without about 10. Without it posters of films that only have a file name come late | Home works without |
| A TMDB key, to try once | Everything with it ran against a stand-in only | Yes |
| Keys of OMDb and Trakt, to try once | Marks of IMDb and Trakt for episodes | Yes |
| Reading the terms of Plex | Before moving over from Plex is offered | Parts, against a stand-in |
| An Emby server, to try once | Moving over ran against a stand-in only | Yes |
| The size of the Docker image | It grows from 19 MB to 379 MB (about 148 MB to fetch), because it has the ffmpeg of the Jellyfin project in it | Yes |
| A real Chromecast, a DLNA TV of Samsung and of LG, an AirPlay TV | Casting ran against stand-ins only | Yes |
| Apple's permission `com.apple.developer.networking.multicast` | The iPhone may look for screens itself; without it Home looks | |
| Films and shows of one's own, to try skipping the intro | Only made episodes were tried | Yes |
| Any LG (from 2018) or Samsung TV, to open Home's address in its browser once | The app for them ran in browsers as old as theirs, not on a TV. It needs no account | Yes |
| Reading the terms of OpenSubtitles | Their page refuses automated readers. Before a search there is built, somebody has to read them | Subtitles one brings oneself work |
| Accounts of LG, Samsung, Apple and Roku | To hand in the apps for these TVs | |
