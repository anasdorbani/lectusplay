# The library of LectusPlay Home

How Home knows films, shows, music and the rest, and how apps ask for them. [home.md](home.md) says how devices join and keep together; this is about what they watch.

## Parts

| Where | What it does |
|---|---|
| `apps/home/library` | folders, names, NFO, what is in a file, the index, edits, pictures |
| `apps/home/know` | asks outside: TMDB (with the owner's key), TVmaze, Wikipedia and Wikidata. Knows nothing of files |
| `apps/home/convert` | decides how something plays on a device, runs ffmpeg, makes the pieces of a stream |
| `apps/home/src/media` | `/media`: the questions of apps |
| `apps/home/src/admin` | `/v1/library`, `/v1/moving` and the other calls of the admin |

None of it is in the small Home of a phone or a TV. A device that is the home without a library says so (`"library"` is missing in `hello`), and apps use `/v1/films` as before.

## Numbers

- A folder has an id: `films` for the first one given with `--films`, otherwise 8 hex, made once. Further folders given at the start have the first 8 hex of SHA-256 of their path, so it is the same at every start.
- A file is the first 32 hex of SHA-256 of its way inside its folder, with `<folder id>/` in front unless the folder is `films`. The first 16 are the number 0.3.0 gave it, so every place in a film is found again. A film is called by the number of its first file; each of its files leads to it.
- A file that was moved or renamed keeps its number: it is known again by size and time (and by its place on the disk where the system says it). These numbers are also in `moved.json`, for when the index has to be made again.
- A better copy in the place of a film keeps the number, too, but another film must never get it. So both must lie in the same folder (not directly at the top), both names must say the same title and year or the same episode, and no other number in brackets. Without a year it only counts when both happen within one look. A file that is written over in the same place with the same name is always the same film.
- A show is 32 hex of its folder and name, and also has the name 0.3.0 gave it (`LectusId`: its tidy name, `names::same`, with `-<year>` when two have the same). An app uses `LectusId` as the `xid` of a show when it is there, and the first 16 hex for everything else.
- Every call takes any of these: 32 hex, 16 hex, 32 hex with hyphens, or the `LectusId`.
- The service is still `folder` with the `sid` of `folder\n<home id>`.

## Where a fact comes from

Four layers, the first that knows something wins: `hand` (what somebody typed), `nfo`, `outside` (know), `name` (the file). They are kept apart, so a change by hand can be taken back, and looking outside again never touches what a person wrote. Pictures: `hand`, beside the file, outside, a still of the film.

Nothing is sent outside but a name and a year, or the number a title has at IMDb and the like. A folder of the kind `home` never asks outside. The owner can switch it off for all.

- **How sure.** Below 0.75 nothing of what was found is used, and the title is in `unsure`. Nobody knows it: asked again after a week, everything else after a month.
- **By hand.** What a person says is written down before it is shown: names, stories and pictures, editions, intros, which title it is, what is joined or parted, collections. It is found again by the files when an item gets another number.
- **Collections.** Films of one set become a collection by themselves when at least two are there (`sets` in the settings). One that a person changed or took away stays so. Without a picture of its own it shows the one of its first film.
- **Episodes counted from the first** ("Night Boat - 137") get their season when somebody outside knows how many episodes each has.
- **NFO files** are written only when the owner wants it (`nfo`), and only for what is known from outside or by hand: `<film>.nfo`, `tvshow.nfo`, `season.nfo`, `<episode>.nfo`. The first lines have a sum of the rest. One without it, or changed since, is somebody's own: it is read and never written over, and where such a one speaks for a title no other is written. Of its own ones Home reads only the numbers elsewhere and what a person had typed, and only when it does not know the title yet.

## Looking through the folders

- All at the start; then at once where the system tells what changes (Linux, disks of this computer), after five quiet seconds, so that a copied season is one look. Elsewhere, and when there are more folders than the system lets a program watch, every quarter of an hour at the folders whose time changed. Once in the night at everything.
- A file that is still being written waits until it lay still for five seconds.
- When a disk is off its titles stay. A folder that is suddenly empty counts as a disk that is off for a day.
- `.nomedia` or an empty `.ignore` leaves a folder out; an `.ignore` with lines leaves out what they name (`*.ts`, `!kept.ts`).

## Pictures

Fetched once and then files. Posters and wide pictures come ahead of time in the background, the newest titles first, until 4 GB are full; stills of episodes when they are asked for. What somebody waits for goes first. After five seconds the answer is 404 and the download goes on: an app asks again a little later.

## Music, photos and books

In the same shelf, but only from folders of the kinds `music`, `photos`, `books` and `audiobooks`; in all others nothing changes. Nothing about them is asked outside. An item has the fields below in `more`, films have none. What the file itself says stands in the layer `name`, before what folders and names say. Music is built; photos and books come next.

| Item | Made of | Belongs to | Beside the usual facts |
|---|---|---|---|
| Song | one sound file | its album, or nothing when it has none | `season` is the disc, `number` the track, composers in `people`; `more`: `artists` and `album_artists` (`{name, id}`), `album`, loudness (`gain`, `album_gain` in dB for -18 LUFS), `words` |
| Album | songs with the same album and album artist; without tags, a folder (`CD1`, `Disc 2` in it are its discs) | its first album artist | year, genres, `more` with `artists`, `album_artists` and `gain`; its songs are `within` it by disc and track. The same songs twice, such as FLAC and MP3, are two albums |
| Artist | every name that songs or albums give | none, and no folder | number made of the name, so the same in every folder; story from `artist.nfo`; albums `within` them; `members`: these albums, and songs of theirs elsewhere |
| Photo | one picture (a video among them is a `Video`) | its folder | day and time, size, camera, place, from EXIF; shown the right way up |
| Photo album | a folder with photos | the folder above it | |
| Book | EPUB, PDF, CBZ | none | author in `people`, series and number in `more`; cover from the file |
| Audiobook | an M4B, or a folder of sound files as one item with parts | none | author, reader, chapters: those of the file, or one for each part |

- Tags are read by Home itself (`lofty`), which takes less than a thousandth of a second for each; only what that cannot read, such as WMA, goes through ffprobe. Until a song is read it stands in no album and has no `more`. Films are always read first.
- **Cover** of an album: `cover`, `folder`, `front` or `album` beside the songs, then the one in the first song that has one. An artist has `artist` or `folder` in their own folder, otherwise the cover of the first album.
- **Words** of a song: `.lrc` with the same name, then the tag. `Library::words` reads them when somebody asks; they are not in the index.
- Songs keep their number when they get other tags or another name, or when a FLAC takes the place of the MP3 of the same name. An album keeps its number with most of its songs.
- An album without an album artist whose songs are by several people belongs to "Various Artists".

What clients ask for these kinds, as with Jellyfin:

| Kind | Questions | Fields |
|---|---|---|
| MusicArtist | `/Artists`, `/Artists/AlbumArtists`, `/Artists/<name>`, `/Items/<id>` | `ChildCount`, `Overview` |
| MusicAlbum | `/Items?includeItemTypes=MusicAlbum` with `albumArtistIds`, `contributingArtistIds`, `artistIds`, `genreIds`, `years`; `/Items/Latest`; `/MusicGenres` | `AlbumArtist`, `AlbumArtists[{Name,Id}]`, `Artists`, `ProductionYear`, `NormalizationGain` |
| Audio | `/Items?parentId=<album>&sortBy=ParentIndexNumber,IndexNumber`, `/Items?includeItemTypes=Audio&artistIds=&albumIds=`, `/Items/<id>/InstantMix`; `/Audio/<id>/universal`, `/Audio/<id>/stream`, `/Audio/<id>/Lyrics` | `Album`, `AlbumId`, `AlbumPrimaryImageTag`, `AlbumArtist`, `Artists`, `ArtistItems[{Name,Id}]`, `IndexNumber`, `ParentIndexNumber`, `HasLyrics`, `NormalizationGain`, `MediaSources` |
| PhotoAlbum, Photo | `/Items?parentId=`, `/Items/<id>/Images/Primary`, `/Items/<id>/Download` | `Width`, `Height`, `PremiereDate`, `CameraMake`, `CameraModel`, `ImageOrientation`, `ExposureTime`, `Aperture`, `FocalLength`, `IsoSpeedRating`, `Latitude`, `Longitude`, `Album`, `AlbumId` |
| Book | `/Items?includeItemTypes=Book`, `/Items/<id>/Download` | `People`, `SeriesName`, `IndexNumber` |
| AudioBook | `/Items?includeItemTypes=AudioBook`, `/Audio/<id>/...` | `People`, `Chapters`, `RunTimeTicks`, `MediaSources` |

An artist can have songs in several folders and has no folder of their own that counts for limits: whoever sees one of their songs sees them, as with collections.

## On the disk

`library/` in the data folder: `settings.json` (folders, language, keys; mode 600), `index` (what is known; can be made again), `hand.jsonl` (what people said, a line for each change; the only thing here that cannot be made again), `moved.json` (numbers of files that were moved), `know/` (answers from outside, so that nobody is asked twice), `pictures/` (`own/` brought by people, `from/` fetched, `small/` made smaller), `timeline/`, `work/` (pieces of streams, emptied at the start). Beside `library/` is `tools/`, where Home puts an ffmpeg it fetched itself; the library uses the ffprobe there when the system has none.

## `/media`: what apps ask

The questions and answers are those of Jellyfin 12, as far as they are needed, so one client in each app speaks to all three. Base: `http://<home>/media`.

- **Who.** The token of the device (home.md), as `Authorization: Bearer <token>`, `Authorization: MediaBrowser ..., Token="<token>"`, `X-Emby-Token`, or `?ApiKey=`, `?api_key=`, `?token=`. A user id is the `who` of a person; where an app wants 32 hex it is `1ec7a50000004000` and the `who` as 16 hex, and both are understood everywhere. Without a user id it is the person of the device, and for one that joined with a code nobody, so without limits. A device that signed in as somebody may only name that person; the admin's and those that joined with a code may name all. Home looks at the limits of who is named (ages, folders), whatever the app does itself.
- **Added to an item:** `LectusId`, `LectusFolder` (the id of its folder), `LectusFolders` (all folders it lies in, a show also those of its episodes, `LectusFolder` first: a list for a device of the whole home has all of them, one for a person only those they may see), `LectusEdition`.
- **Added to a media source:** its `Id` is the number of the file; `LectusEdition`; `LectusFolder`, as a version may lie in another folder than the first one, also in a list with `fields=MediaSources`.
- **Views** (`/UserViews`) are the folders. Their `Id` is 32 hex made of the folder's own id, which is in `LectusFolder`; `parentId` takes both.
- **Pictures** (`/Items/<id>/Images/...`) need no token when their `tag` is right, as the `<img>` of a page and the pictures of an app are fetched without headers: only Home can make it, and it belongs to that one picture. Without a right tag the token counts as everywhere. They come in fixed sizes, the next larger than what was asked for.
- **Limits of a folder** (`<sid>:1`) hide its films and shows; `<sid>:2` hides only its shows.
- **A show in several folders** has the episodes of all of them, and an episode one source for each file. Whoever may not see a folder gets none of its episodes, files and pictures, and they are not counted either; `LectusFolder` is then the first folder they may see. This goes by the `userId`, so an app on a device of the whole home must say who watches when that person has limits. For a browser Home adds it to the address of what is played.
- **Order** is by name without "The" or "A" in front, which is what `SortName` says; `nameStartsWith` means the same.
- **Converting.** `PlaybackInfo` with a `DeviceProfile` says how each file plays: as it is, or with a `TranscodingUrl`, a list of pieces that are made while they are watched. `DELETE /Videos/ActiveEncodings?playSessionId=` or `/Sessions/Playing/Stopped` ends it. Subtitles come in the form that is asked for: `/Videos/<id>/<source>/Subtitles/<number>/0/Stream.vtt` (or `srt`, `ass`).
- `/Items` takes `includeItemTypes=Movie,Video` for films and what is only somebody's own, and `LectusEdition` may stand on a media source: the name of that version.
- `GET /System/Info/Public` says `"LectusPlay": "<version>"`.
- Places (`/Sessions/Playing...`, `/UserPlayedItems`, `/UserItems/.../UserData`, `/UserFavoriteItems`) become the records of home.md (`seen|`, `list|`). LectusPlay's own apps write those records themselves, and only tell Home what plays now.

**Other apps.** Apps made for Jellyfin (Kodi, Swiftfin, Findroid, ...) can use Home when the admin switches "Other apps" on; it is off at first. Then signing in with a name and a password works there (`/Users/AuthenticateByName`; the password goes over the home network as with Jellyfin itself), or with Quick Connect, whose code is typed in LectusPlay under Your devices, and Home answers the call "Who is JellyfinServer?".

## `/v1/library`: what the admin does

For the admin's devices and those that joined with a code; others get 403 `{"why":"own"}`. In a browser the same goes over the line as `home_ask`: `["GET", "/v1/library", null]`. All bodies and answers are JSON.

| Call | What |
|---|---|
| `GET /v1/library` | `{folders:[{id,name,path,kind,there,count,fixed}], scan:{on,folder,done,of,since,last,words}, counts:{movies,shows,episodes,videos,extras,collections,artists,albums,songs,unsure}, settings:{language,country,outside,nfo,tmdb,others,sets}}` (`tmdb` only says whether there is a key) |
| `GET /v1/library/places?path=` | `{path, up, folders:[{name,path}]}`: folders of the computer, to choose from |
| `POST /v1/library/folders` `{name,path,kind}` | adds one. `kind`: `films`, `shows`, `mixed`, `home`, `music`, `photos`, `books`, `audiobooks` |
| `PUT`, `DELETE /v1/library/folders/<id>` | changes or takes away; no file is ever touched |
| `POST /v1/library/scan` `{folder?, all?}` | looks now; `all` reads every file again |
| `PUT /v1/library/settings` | any of the settings; `tmdb` is the key, `""` takes it away; 400 `{"why":"key"}` when TMDB does not know it |
| `GET /v1/library/unsure` | `{items:[{id,kind,name,year,picture,file}]}`: nothing was found, or it is not sure |
| `GET /v1/library/match/<id>?q=&year=` | `{found:[{from,key,name,year,about,picture}]}` |
| `POST /v1/library/match/<id>` `{from,key}` | this is it; `{"from":"none"}`: none of them, and never asked again; `{"from":""}`: look anew |
| `GET /v1/library/item/<id>` | everything that is known, with `from` for each field, and its files |
| `PUT /v1/library/item/<id>` | the layer `hand`: `{name,original,sort,year,date,about,tagline,genres,tags,age,people,edition:{<file>:""},...}`; `null` takes a field back |
| `GET /v1/library/pictures/<id>?kind=` | what there is to choose from; `PUT` `{kind,url}` chooses, `{kind,data}` brings one (base64) |
| `POST /v1/library/join` `{ids:[]}`, `POST /v1/library/part` `{id}` | several entries are one film, or one is several |
| `GET`, `POST /v1/library/collections`; `PUT`, `DELETE .../<id>` | `{name, items:[ids], about, picture}` |

## `/v1/converter` and `/v1/quick`

For the admin, as `/v1/library`; also as `home_ask`.

| Call | What |
|---|---|
| `GET /v1/converter` | `{tools:{version,probe}, settings, report, testing, getting:{on,part,words}, going:[...]}`: which ffmpeg (null for none), what the last test found, whether one is fetched now and how far (0 to 1), and what is converted now |
| `PUT /v1/converter` | any of the settings: `hardware`, `device`, `most_at_once`, `most_away`, `software_threads`, `tone_map`, `hevc`, `draw_styled`, `quality` |
| `POST /v1/converter/test` | tries what this computer can do; `testing` is false when it is over |
| `POST /v1/converter/get` | fetches ffmpeg |

`POST /v1/quick` `{code, who?}`, for everybody who is signed in: lets the app in that shows these six digits (Quick Connect), as oneself; the admin also as `who`. 404 `{"why":"code"}` for other digits, 403 `{"why":"others"}` while "Other apps" is off.

## `/v1/moving`: a household comes over

For the admin, as `/v1/library`; also as `home_ask`. The calls, one after the other, are in the top comment of `apps/home/moving/src/lib.rs`: `look`, `login` or `code`, `people`, `amounts`, `start`, then `GET /v1/moving` for how far it is, `left` for what is not here yet, and `DELETE /v1/moving` at the end. What went wrong is 400 `{"why":"<in a word or two>","words":"<a sentence for people>"}`; over the line of a browser only the sentence comes.

- `POST /v1/moving/start` has the choice for each person, `{"is":{"who":"0"}}`, `{"new":{"name","face","color","kids"}}` or `"leave"`, and in `folders` the folder of Home for each library there, as the admin confirmed it: `{"<its id>":"films"}`. It answers with the state as soon as it is on its way.
- `GET /v1/moving/picture/<id>` gives `{sort, data}`, `data` in base64, so it is the same over the line of a browser.
- Records keep the time of the old server, so what is newer wins, whichever side it is from.
- After every new shelf, at most once a minute, Home looks whether something that was missing is here now. It does not need the old server for that.
- The address, the name, the password and the token stay in memory. What is kept in `<data>/moving` is what came and what is missing.

## What `folder|` limits mean

The groups of a person's limits (home.md, Admin) for this service are its folders: `groups: {"<sid>:1": {"mode":"not","ids":["<folder id>"]}}`.
