# From Jellyfin or Emby to LectusPlay

What a home with Jellyfin or Emby has, what LectusPlay 0.3.0 had when this began (read in its code, 31 December 2026), and what is built for it. A row is done when "Now" says where it was tested.

"J" is Jellyfin 12, "E" is Emby 4.10. "paid" is Emby Premiere, "plug-in" is a Jellyfin plug-in. How it is built stands in [library.md](library.md).

## 1. The library

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Several folders: films, shows, mixed | Yes | Yes | One `--films` folder, mixed | Any number of folders, each with its kind, added in the app | Home only: program tested with films and shows together; no page to add them |
| Names of files and folders | Yes | Yes | Yes, `folder.rs`, in many languages | Provider numbers in names, several episodes in a file, dates | Tested in the library, also absolute numbers |
| Sees new files by itself | Yes | Yes | Looks again when asked, at most once a minute | Watches the folders, and a full look at night | Tested with the real program: a new film came into an open browser in about 25 s |
| A second look at a large library | Minutes to days, a known complaint | Yes | Reads every name again, nothing is kept | Only what changed; the index is kept | 50,000 made-up files: 0.2 to 1.1 s on the owner's computer |
| Moved or renamed files keep their history | No | No | No, the number is made of the path | The file is known again by size, time and place on the disk | Tested in the library |
| NFO files | Yes | Yes | No | Read, and written when the owner wants it | Read: seen on TV and phone (emulators), computer (Linux), browser. Written: tested in the library, no page to switch it on |
| Pictures beside the films | Yes | Yes | In a folder of this computer; Home does not give them out | All common names, also backdrops, logos and pictures of episodes | Seen on TV and phone (emulators), computer (Linux), browser |
| Stories, cast, genres, ages, ratings from outside | TMDB, OMDb | TMDB, TVDB | For a title that is opened: Wikipedia, TVmaze, TMDB with a key | Kept for the whole library, without a key and with one | Without a key: seen on TV (emulator) and computer (Linux), minutes late for films with only a name. TMDB: only against a stand-in |
| Pictures from outside | Yes | Yes | No posters for own films | Without a key TVmaze and Wikimedia; with one TMDB | Without a key: seen on TV (emulator) and computer (Linux); newer films rarely have one. TMDB: only against a stand-in |
| In the owner's language | Yes | Yes | No | Yes | |
| Putting a wrong match right | Yes | Yes | No | Search, choose, or "none of these" | Home only: calls tested; no page |
| Changing names, stories, pictures by hand | Yes | Yes | No | Yes; what was changed stays | Home only: calls tested; no page |
| Collections, by themselves and by hand | plug-in, by hand | Yes | No | Both | Home only: calls tested. The TV app has the page, tested without a screen |
| Versions: 4K, languages | Yes | Yes | Yes, by name | From what is really in the file | |
| Editions: Director's cut | Yes | Yes | A label | Editions beside versions | |
| Extras and trailers beside a film | Yes | Yes | Left out | On the title's page | |
| Home videos | Yes | Yes | As films, by file name | A kind of folder of its own, never looked up outside | |
| Theme music | Yes | Yes | No | Plays softly on a title's page when it is there, off at first | |
| A short film before the film | plug-in | paid | No | From a folder the owner names, off at first | |
| What is in a file: sizes, sounds, subtitles | Yes | Yes | When a browser plays it | Kept for every file | Tested in the library |
| Who may see which folder | Yes | Yes | The folder of Home is one service | For each folder and each person | Tested in the browser with a child, and in the tests of TV, phone and computer apps |
| Highest age | Yes | Yes | For services with ages | From the library's own ages, at the server | Tested in the browser with a child, and in the tests of TV, phone and computer apps |

## 2. Moving over

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| People | | | No | From Jellyfin and Emby with an admin's login | Home only: with their limits, tested against a stand-in of Jellyfin; no page |
| What was seen, places, when | | | Two ways for one person at a time, live from the server | Once for everybody, again without doubles | Home only: whole way tested against a stand-in of Jellyfin, a second time without doubles. Emby and Plex only in parts |
| Favourites | | | No | Into My list | Home only: the same |
| Playlists | Yes | Yes | None | Playlists, and their import | Home only: the same |
| Collections | Yes | Yes | None | Yes | Home only: the same |
| From Plex | | | No | With the address and a token of the owner's server | Home only: only parts, against a stand-in; the terms of Plex are not read yet |
| Libraries and their folders | | | No | Offers the same folders when Home can see them | |

## 3. Playing on every device

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| As it is, or only repacked | Yes | Yes | Apps as it is; browser with new sound | Repacked for what cannot open the file | Home only: tested with the converter |
| Converting the picture | Yes | Yes | Never | Yes, HLS, also from the middle | An HEVC film played in the browser. Other apps do not ask for it yet |
| With the graphics chip | Yes | paid | No | VAAPI, QSV, NVENC, VideoToolbox, then the processor | Intel (QSV, VAAPI) on the owner's computer. NVIDIA, AMD and Mac not tried |
| Says why it does not work | An error number | Yes | | Tests itself, one plain sentence | Home only: tested |
| HDR to normal colours | Yes | paid | No | Yes | Home only: made HDR10 and HLG tests; no real Dolby Vision |
| Subtitles drawn into the picture | Yes | Yes | No | Only when the player cannot draw them | Home only: tested |
| Choosing a quality | Yes | Yes | Only for Jellyfin and Emby films | For own films too | |
| By the speed of the connection | At the start | At the start | No | At the start and while it plays | |
| Limits: how many, how large away from home | Yes | Yes | 12 sounds at once | Yes | |
| Subtitles from outside, kept beside the film | plug-in | Yes | In the player of the TV; not kept | Kept on Home | |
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
| Recording on the server | Yes | paid | On the TV, a phone or a computer itself | On Home, from the channels of the TV services | A part of its own, tested end to end against a made TV service; not joined to Home or the apps |
| Whole series, only new ones | Yes | paid | No | Yes, with how many to keep | The same |
| Two at once, too few screens | Yes | paid | No | Says which one loses, and other times | The same |
| Space | Partly | Partly | No | A limit, the oldest seen go first | The same; a really full disk not tried |
| Goes on after the connection breaks | Often not | ? | On the device | Yes, in one file, and says what is missing | The same, also after being killed twice |
| Adverts in recordings | Needs a plug-in | ? | No | Found as marks, with a button to skip | The same, in a made clip only |
| Into the library with proper names | Often wrong | Yes | No | Yes | The same; not yet a folder of the library |
| Tuner at home (HDHomeRun) | Yes | paid | As a playlist link | Found by itself | The same, against a stand-in of the box |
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
| Photos, by day and folder | Yes | Yes | No | Yes, with a slide show | Home only: tested in the library, also real iPhone, Samsung and Xiaomi photos; no page |
| Books and comics | Yes | ? | No | EPUB, PDF, CBZ | Home only: tested in the library; no page |
| Audiobooks | Yes | Yes | No | With chapters, speed and a place for each person | Home only: tested in the library; no page |
| Podcasts | ? | paid | No | By the address of their feed | |

## 7. Away from home

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| A private way | On your own | Emby Connect | Tailscale, by typing its address | A guided page that sees where it stands | |
| HTTPS | Yes | Yes | No | By Tailscale's certificate or a reverse proxy | Home only: behind the real Caddy and nginx. Tailscale's and Traefik's way are only written down |
| Behind a reverse proxy | Yes | Yes | Refused: only home addresses are answered | A named address the admin allows, off at first | Home only: behind the real Caddy and nginx, with false headers; a browser needs an address without a path; no page |
| Finds the right address by itself | No | Yes | A device knows only the address it joined with; to work away it has to leave and sign in again | A device keeps several addresses of the same Home (at home, Tailscale, a name of your own), learns new ones from Home, and uses the one that answers | Home and the core tested, also that a stranger never gets the login; not in the apps |

## 8. Together, and looking after it

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Watching together | Yes | No | No | Yes | |
| Chromecast, AirPlay, DLNA | Yes, a plug-in for DLNA | Yes | To the TV app only | Yes | A part of its own, only against stand-ins; not joined to the apps |
| Remote for another device | Yes | Yes | For the TV app | Any device to any other | |
| Webhooks | plug-in | paid | No | Yes | |
| Open, described API, keys | Yes | Yes | docs/home.md, no keys | Yes; also what apps for Jellyfin need | |
| Plug-ins | In the server itself | In the server itself | No | Small programs of their own that only get what they were allowed | |
| Who watches now, what was watched | Partly | paid | No | Yes | |
| Backup and restore | Yes | paid | A copy of one file by hand | One press, by itself each week, and before each update | Home only: tested with the real program, also killed 24 times in the middle; no page |
| Going back after an update | No | ? | No | The copy made before the update can be put back | Home only: a copy is made before a new version starts, 0.3.0 reads it again; no page |
| More than 6 people | Yes | Yes | No | Yes | Home only: tested with 60; the apps still stop at 6 |
| Several admins | Yes | Yes | One | Yes | Home only: tested; no page |
| Guests | A user | A user | No | A link to a film or a folder, for so long | |
| Log and state for the admin | Yes | Yes | No | Yes, in plain words | |

## 9. More screens

What each needs, what can be done here and what only the owner can give: [screens.md](screens.md).

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| LG | Yes | Yes | No | App | Joining, who is watching, Home, movies, shows, titles, episodes, people, playing, continuing, search, live TV: tested with the keys of a remote in browsers, not on a TV. Home gives it at `/tv/`; the package (.ipk) is a frame around it. Music, photos and live TV away from home work there, too; no books yet |
| Samsung | Newer ones | Yes | No | App | The same app. The package has to be signed with the owner's Samsung account |
| Roku | Yes | Yes | No | App | Only what it needs is written down |
| Apple TV | Beta | Yes | No | App | Only what it needs is written down |
| Apps made for Jellyfin (Kodi, Xbox, ...) | Yes | | No | Work with Home when the owner allows it | |

## The same on every device

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Several TV services and playlists at once | Yes | Yes | On the TV together in the same lists; on phones, computers and in the browser only one at a time | Together everywhere, each switched on and off by itself | Together everywhere: `real_test.dart` |

## Everything in depth

What the page of a film has, with marks from several places and well-drawn details, for everything else too. Asked for by the owner. A mark is only shown when it really exists; none is made up or worked out in silence.

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Films: marks of several places, critics, reviews, people | One or two marks | One or two marks | Yes | Awards, facts and numbers beside it | The new page is in the TV app: seen in the emulator. Awards not yet |
| Shows | One mark | One mark | The same marks as films | Marks of each season as a line, so that one sees where it is good | |
| Seasons | No | No | A list of episodes | A page of its own: story, marks, people, the best episodes | The core gets them; no page yet |
| Episodes | One mark | One mark | Picture, name, story | A page of its own: marks from TVmaze, TMDB, IMDb (OMDb key) and Trakt, guests, who wrote and directed it, pictures, reviews | The core gets them: all 1,061 episodes of ten shows have a mark without a key. TMDB, IMDb and Trakt only against stand-ins. No page yet |
| People | Name, picture, story | Name, picture, story | Their films | Life, awards, best known for, what is here and what is not | The core gets them. The TV app has the page, tested without a screen |
| Channels and programmes | No | No | Story of the programme | A film or show on now gets the same marks and people | |
| Albums, books | No | No | None | Marks where open ones exist, people, story | |

## Live TV

What people expect of an app for TV channels, and what neither app here had. Jellyfin and Emby are servers first; "?" was not looked up.

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Hiding a single channel | ? | Yes, by unticking | Only a whole group, by the limits | Hold OK on a channel, Hide; all of them together in Settings, to bring back. For each person | In the core, tested with 30,000 channels; not in the apps |
| Renaming a channel | ? | ? | No | For the whole home; search finds the old name too | In the core and the recorder; not in the apps |
| Groups of one's own | ? | ? | Lists of one's own in My list, which can hold channels, but not in Live TV | In front of the groups of the service, in an order of one's own. For each person | In the core; not in the apps |
| Matching a channel to its guide by hand | Yes | Yes | No, by the service's number or by the name | Choose from the guide's channels, the likeliest first. For the whole home | In the core and the recorder; not in the apps |
| Moving a channel's guide by some hours | ? | ? | No | In steps of half an hour, seen at once. For the whole home | In the core and the recorder; not in the apps |
| Newest or oldest episode first | ? | ? | Always the oldest first | A choice for each show and person | In the core. In the TV app, tested without a screen |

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
