# From Jellyfin or Emby to LectusPlay

What a home with Jellyfin or Emby has, what LectusPlay 0.3.0 had when this began (read in its code, 31 December 2026), and what is built for it. A row is done when "Now" says where it was tested.

"J" is Jellyfin 12, "E" is Emby 4.10. "paid" is Emby Premiere, "plug-in" is a Jellyfin plug-in. How it is built stands in [library.md](library.md).

## 1. The library

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Several folders: films, shows, mixed | Yes | Yes | One `--films` folder, mixed | Any number of folders, each with its kind, added in the app | |
| Names of files and folders | Yes | Yes | Yes, `folder.rs`, in many languages | Provider numbers in names, several episodes in a file, dates | |
| Sees new files by itself | Yes | Yes | Looks again when asked, at most once a minute | Watches the folders, and a full look at night | |
| A second look at a large library | Minutes to days, a known complaint | Yes | Reads every name again, nothing is kept | Only what changed; the index is kept | |
| Moved or renamed files keep their history | No | No | No, the number is made of the path | The file is known again by size, time and place on the disk | |
| NFO files | Yes | Yes | No | Read, and written when the owner wants it | |
| Pictures beside the films | Yes | Yes | In a folder of this computer; Home does not give them out | All common names, also backdrops, logos and pictures of episodes | |
| Stories, cast, genres, ages, ratings from outside | TMDB, OMDb | TMDB, TVDB | For a title that is opened: Wikipedia, TVmaze, TMDB with a key | Kept for the whole library, without a key and with one | |
| Pictures from outside | Yes | Yes | No posters for own films | Without a key TVmaze and Wikimedia; with one TMDB | |
| In the owner's language | Yes | Yes | No | Yes | |
| Putting a wrong match right | Yes | Yes | No | Search, choose, or "none of these" | |
| Changing names, stories, pictures by hand | Yes | Yes | No | Yes; what was changed stays | |
| Collections, by themselves and by hand | plug-in, by hand | Yes | No | Both | |
| Versions: 4K, languages | Yes | Yes | Yes, by name | From what is really in the file | |
| Editions: Director's cut | Yes | Yes | A label | Editions beside versions | |
| Extras and trailers beside a film | Yes | Yes | Left out | On the title's page | |
| Home videos | Yes | Yes | As films, by file name | A kind of folder of its own, never looked up outside | |
| Theme music | Yes | Yes | No | Plays softly on a title's page when it is there, off at first | |
| A short film before the film | plug-in | paid | No | From a folder the owner names, off at first | |
| What is in a file: sizes, sounds, subtitles | Yes | Yes | When a browser plays it | Kept for every file | |
| Who may see which folder | Yes | Yes | The folder of Home is one service | For each folder and each person | |
| Highest age | Yes | Yes | For services with ages | From the library's own ages, at the server | |

## 2. Moving over

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| People | | | No | From Jellyfin and Emby with an admin's login | |
| What was seen, places, when | | | Two ways for one person at a time, live from the server | Once for everybody, again without doubles | |
| Favourites | | | No | Into My list | |
| Playlists | Yes | Yes | None | Playlists, and their import | |
| Collections | Yes | Yes | None | Yes | |
| From Plex | | | No | With the address and a token of the owner's server | |
| Libraries and their folders | | | No | Offers the same folders when Home can see them | |

## 3. Playing on every device

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| As it is, or only repacked | Yes | Yes | Apps as it is; browser with new sound | Repacked for what cannot open the file | |
| Converting the picture | Yes | Yes | Never | Yes, HLS, also from the middle | |
| With the graphics chip | Yes | paid | No | VAAPI, QSV, NVENC, VideoToolbox, then the processor | |
| Says why it does not work | An error number | Yes | | Tests itself, one plain sentence | |
| HDR to normal colours | Yes | paid | No | Yes | |
| Subtitles drawn into the picture | Yes | Yes | No | Only when the player cannot draw them | |
| Choosing a quality | Yes | Yes | Only for Jellyfin and Emby films | For own films too | |
| By the speed of the connection | At the start | At the start | No | At the start and while it plays | |
| Limits: how many, how large away from home | Yes | Yes | 12 sounds at once | Yes | |
| Subtitles from outside, kept beside the film | plug-in | Yes | In the player of the TV; not kept | Kept on Home | |
| Chosen sound and subtitles stay for the next episode | Often lost | Yes | In the apps | The same on every device, for each person and show | |

## 4. Without a connection

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Films and episodes on phone, tablet, computer | Files only | paid | No | In the app, smaller ones made by Home | |
| New episodes by themselves | No | paid | No | The next few of a show; seen ones go | |
| Places go home later | No | paid | Records already wait for Home | The same way | |

## 5. Recording and the timeline

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Recording on the server | Yes | paid | On the TV, a phone or a computer itself | On Home, from the channels of the TV services | |
| Whole series, only new ones | Yes | paid | No | Yes, with how many to keep | |
| Two at once, too few screens | Yes | paid | No | Says which one loses, and other times | |
| Space | Partly | Partly | No | A limit, the oldest seen go first | |
| Goes on after the connection breaks | Often not | ? | On the device | Yes, in one file, and says what is missing | |
| Adverts in recordings | Needs a plug-in | ? | No | Found as marks, with a button to skip | |
| Into the library with proper names | Often wrong | Yes | No | Yes | |
| Tuner at home (HDHomeRun) | Yes | paid | As a playlist link | Found by itself | |
| Pictures along the timeline | Yes | Yes | No | Yes | |
| Chapters | Yes | Yes | From the file in the apps | Kept by Home, with pictures | |
| Skip intro and credits | plug-in | paid | By chapters, from a service, or marked by hand | Found by Home by itself | |

## 6. Music, photos, books

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Albums, artists, songs, genres | Yes | Yes | No | Yes, from the tags in the files | |
| Without gaps, evenly loud | Yes | Yes | No | Yes | |
| Words of a song | Yes | paid | No | From files and tags | |
| Plays on in the background | Yes | Yes | No | Yes | |
| Photos, by day and folder | Yes | Yes | No | Yes, with a slide show | |
| Books and comics | Yes | ? | No | EPUB, PDF, CBZ | |
| Audiobooks | Yes | Yes | No | With chapters, speed and a place for each person | |
| Podcasts | ? | paid | No | By the address of their feed | |

## 7. Away from home

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| A private way | On your own | Emby Connect | Tailscale, by typing its address | A guided page that sees where it stands | |
| HTTPS | Yes | Yes | No | By Tailscale's certificate or a reverse proxy | |
| Behind a reverse proxy | Yes | Yes | Refused: only home addresses are answered | A named address the admin allows, off at first | |
| Finds the right address by itself | No | Yes | A device knows only the address it joined with; to work away it has to leave and sign in again | A device keeps several addresses of the same Home (at home, Tailscale, a name of your own), learns new ones from Home, and uses the one that answers | |

## 8. Together, and looking after it

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Watching together | Yes | No | No | Yes | |
| Chromecast, AirPlay, DLNA | Yes, a plug-in for DLNA | Yes | To the TV app only | Yes | |
| Remote for another device | Yes | Yes | For the TV app | Any device to any other | |
| Webhooks | plug-in | paid | No | Yes | |
| Open, described API, keys | Yes | Yes | docs/home.md, no keys | Yes; also what apps for Jellyfin need | |
| Plug-ins | In the server itself | In the server itself | No | Small programs of their own that only get what they were allowed | |
| Who watches now, what was watched | Partly | paid | No | Yes | |
| Backup and restore | Yes | paid | A copy of one file by hand | One press, by itself each week, and before each update | |
| Going back after an update | No | ? | No | The copy made before the update can be put back | |
| More than 6 people | Yes | Yes | No | Yes | |
| Several admins | Yes | Yes | One | Yes | |
| Guests | A user | A user | No | A link to a film or a folder, for so long | |
| Log and state for the admin | Yes | Yes | No | Yes, in plain words | |

## 9. More screens

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| LG | Yes | Yes | No | App | |
| Samsung | Newer ones | Yes | No | App | |
| Roku | Yes | Yes | No | App | |
| Apple TV | Beta | Yes | No | App | |
| Apps made for Jellyfin (Kodi, Xbox, ...) | Yes | | No | Work with Home when the owner allows it | |

## The same on every device

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Several TV services and playlists at once | Yes | Yes | On the TV together in the same lists; on phones, computers and in the browser only one at a time (`use` in `lib/real.dart`, and where one is added) | Together everywhere, each switched on and off by itself | |

## Everything in depth

What the page of a film has, with marks from several places and well-drawn details, for everything else too. Asked for by the owner. A mark is only shown when it really exists; none is made up or worked out in silence.

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Films: marks of several places, critics, reviews, people | One or two marks | One or two marks | Yes | Awards, facts and numbers beside it | |
| Shows | One mark | One mark | The same marks as films | Marks of each season as a line, so that one sees where it is good | |
| Seasons | No | No | A list of episodes | A page of its own: story, marks, people, the best episodes | |
| Episodes | One mark | One mark | Picture, name, story | A page of its own: marks from TVmaze, TMDB, IMDb (OMDb key) and Trakt, guests, who wrote and directed it, pictures, reviews | |
| People | Name, picture, story | Name, picture, story | Their films | Life, awards, best known for, what is here and what is not | |
| Channels and programmes | No | No | Story of the programme | A film or show on now gets the same marks and people | |
| Albums, books | No | No | None | Marks where open ones exist, people, story | |

## Live TV

What people expect of an app for TV channels, and what neither app here had. Jellyfin and Emby are servers first; "?" was not looked up.

| Feature | J | E | LectusPlay 0.3.0 | To build | Now |
|---|---|---|---|---|---|
| Hiding a single channel | ? | Yes, by unticking | Only a whole group, by the limits | Hold OK on a channel, Hide; all of them together in Settings, to bring back. For each person | |
| Renaming a channel | ? | ? | No | For the whole home; search finds the old name too | |
| Groups of one's own | ? | ? | Lists of one's own in My list, which can hold channels, but not in Live TV | In front of the groups of the service, in an order of one's own. For each person | |
| Matching a channel to its guide by hand | Yes | Yes | No, by the service's number or by the name | Choose from the guide's channels, the likeliest first. For the whole home | |
| Moving a channel's guide by some hours | ? | ? | No | In steps of half an hour, seen at once. For the whole home | |
| Newest or oldest episode first | ? | ? | Always the oldest first | A choice for each show and person | |

## Only the owner can give

Filled while building.
