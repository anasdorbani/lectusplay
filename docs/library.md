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
| `apps/home/record` | recording TV ([home.md](home.md#recordings)) |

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

`Facts.marks` are the marks of a title, season or episode, each with its place and scale (`{from,mark,of,votes}`), and `Facts.awards` what it won or was named for (`{name,year,won}`, 20 at most). A place that gave none is not there; the mean of a season's episodes says so in `from`.

Nothing is sent outside but a name and a year, or the number a title has at IMDb and the like. A folder of the kind `home` never asks outside. The owner can switch it off for all.

Without a key films come from Wikimedia, which answers about ten questions a minute as long as Home names no contact (`CONTACT` in `apps/home/know/src/ask.rs`; with one 200). So its hosts, pictures too, share one queue, one place in it stays free for people, and 429 with `Retry-After` stops all of it. It works in levels (`Know::level`): 1 name, year, how the article begins (or Wikidata's sentence) and the poster, fifty titles with about seven questions; 2 the names of people and genres, and posters from the categories; 3 faces, and searches for what is still missing. Each is shown and kept at once, the level stands in the index, and a new start goes on there. What a place leaves out another time stays (`merge::later`). A place that is busy never means that nobody knows a title. TMDB, TVmaze, NFO files and pictures from elsewhere have threads of their own and do not wait.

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

Fetched once and then files. Posters and wide pictures come ahead of time in the background, the newest titles first, until 4 GB are full; stills of episodes when they are asked for. What somebody waits for goes first, and keeps its place while the other side rests. After five seconds the answer is 404 and the download goes on: an app asks again a little later. A picture that is not there, is no picture, or was refused twice while others came, is told of no more: the next one takes its place in the item, and once a day it is tried again.

## Versions, extras and what goes around a film

- **Versions.** `label` comes from what is in the file, not from its name: "4K HDR", "Full HD". Where two look the same, the languages spoken in them stand behind it: "Full HD French". An edition ("Director's cut") comes from the name or from a person. The usual version that is sharpest plays first. A media source needs `edition` and `label` as its `Name`, not the name of the file.
- **Extras** lie in folders ("Trailers", "Deleted Scenes") or say it in their names ("-trailer"), and are items of the sort `extra` within their film or show.
- **Theme.** `themes(id)`: songs and short films that play softly on the page of a title, for a season or an episode those of its show. Empty while `settings.themes` is off, which it is at first. For `/Items/<id>/ThemeMedia`, `ThemeSongs` and `ThemeVideos`.
- **A short film before the film.** `before(id, may)`: any film or video of the folder `settings.before` (the id of a folder of films, home videos or both; "" for none, as at first), another one each time, only before films. For `/Items/<id>/Intros`; an app asks only when a film begins at its start.
- **Subtitles somebody brought.** `bring_words(id, file, language, title, bytes)` keeps SRT, ASS or WebVTT in `words/`, `drop_words(id, file, way)` takes them away. They are in `beside` with a `way` that begins with `data:`; `words_at(way)` says where the file is. The folder of the film is never written to.

## Music, photos and books

In the same shelf, but only from folders of the kinds `music`, `photos`, `books` and `audiobooks`; in all others nothing changes. Nothing about them is asked outside. An item has the fields below in `more`, films have none. What the file itself says stands in the layer `name`, before what folders and names say.

| Item | Made of | Belongs to | Beside the usual facts |
|---|---|---|---|
| Song | one sound file | its album, or nothing when it has none | `season` is the disc, `number` the track, composers in `people`; `more`: `artists` and `album_artists` (`{name, id}`), `album`, loudness (`gain`, `album_gain` in dB for -18 LUFS), `words` |
| Album | songs with the same album and album artist; without tags, a folder (`CD1`, `Disc 2` in it are its discs) | its first album artist | year, genres, `more` with `artists`, `album_artists` and `gain`; its songs are `within` it by disc and track. The same songs twice, such as FLAC and MP3, are two albums |
| Artist | every name that songs or albums give | none, and no folder | number made of the name, so the same in every folder; story from `artist.nfo`; albums `within` them; `members`: these albums, and songs of theirs elsewhere |
| Photo | one picture: JPEG, PNG, WebP, GIF, HEIC, AVIF, TIFF, BMP (a video among them is a `Video`) | its folder | the day in `date`; `more.photo`: `taken` (by the clock of the camera), `wide` and `high` the right way up, `turn` as EXIF counts, `maker`, `model`, `lens`, `exposure`, `aperture`, `focal`, `iso`, and `place`, which only says that there is one |
| Photo album | a folder with photos, or with albums | the folder above it | the day of its first photo, which is its picture, too. `within` it: albums, then photos by their time |
| Book | EPUB, PDF, CBZ; the same name as EPUB and PDF is one book with two files | none | authors in `people` (`part` is `Author`), series in `collection` and its number in `number`, publisher in `studios`; cover from the file |
| Audiobook | one sound file such as M4B, or a folder of numbered ones (`CD1` in it, too) as one item | none | `people` with the parts `Author` and `Reader`; `Item::chapters()` and `Item::ms()`; `more.parts` (`{id, name, ms}`) are the files of one in several, each to be played by its `id` |

- Tags are read by Home itself (`lofty`), which takes less than a thousandth of a second for each; only what that cannot read, such as WMA, goes through ffprobe. Until a song is read it stands in no album and has no `more`. Films are always read first.
- **Cover** of an album: `cover`, `folder`, `front` or `album` beside the songs, then the one in the first song that has one. An artist has `artist` or `folder` in their own folder, otherwise the cover of the first album.
- **Words** of a song: `.lrc` with the same name, then the tag. `Library::words` reads them when somebody asks; they are not in the index.
- Songs keep their number when they get other tags or another name, or when a FLAC takes the place of the MP3 of the same name. An album keeps its number with most of its songs.
- An album without an album artist whose songs are by several people belongs to "Various Artists".
- **Where a photo was taken** is read out of the file when somebody asks (`Library::photo_place`), and is in no index, no log and no smaller picture. Whoever calls it has to look first whether this person may see the photo. Nobody outside is ever asked for the name of a place. The file itself has it, of course, so a download has it, too. A picture never does, in any size: an address of a picture opens without a login, so one with something from a camera in it is always made anew.
- **Photos no browser opens** (HEIC, AVIF, TIFF, BMP) become a JPEG of at most 2560 points by ffmpeg, the first time somebody asks. HEIC of phones is made of tiles: ffmpeg 8 puts them together, for 7.1 Home does; older ones cannot, and then there is no picture. Pictures made out of files are kept up to 3 GB.
- **Books**: an `.opf` of the same name or `metadata.opf` (Calibre) beside it counts more than the book itself, as an `.nfo` does, and `cover.jpg` more than the cover in it.
- `Event::Added` tells new albums, books and audiobooks once, when all that came was read. One more song in an album that was there is no news, nor is a photo.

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

How Home answers them (`apps/home/src/media/music.rs`, `sound.rs`, `shots.rs`):

- **Artists.** `/Artists` are all who play in a song; `/Artists/AlbumArtists` only those with an album that the person may see. `contributingArtistIds` finds what somebody only plays along in.
- **Genres** of music are at `/MusicGenres`; `/Genres` has them only when `includeItemTypes` or `parentId` asks for that.
- **Pictures.** A song without one has that of its album, whose tag is in `AlbumPrimaryImageTag`.
- **Mixes** (`/Items/<id>/InstantMix`, the same under `Songs`, `Albums`, `Artists`, `Playlists`, and `/MusicGenres/<name>/InstantMix`): songs by the same artists or of the same genres, 200 when nobody says how many, in another order each hour. The mix of a song begins with it.
- **Playing.** `/Audio/<id>/universal` gives the file when `container` (`flac`, `ts|mp3`) and `maxStreamingBitrate` allow it. So a player that knows FLAC or Opus names them there and gets the file. Otherwise with `transcodingProtocol=hls` a list of pieces, and without it a whole AAC file (mp4), made once and kept up to 2 GB until the next start: a song takes a few seconds, and it is AAC whatever `audioCodec` says. With `startTimeTicks` a song that has to be made begins there: it is sent while it is made, so without `Content-Length` and with `Accept-Ranges: none`, and its times begin at 0. To go to another place in it, the app asks again. `/Audio/<id>/stream` is the file as it is; with an ending or `audioCodec`, `audioBitRate` it is made the same way, unless `static=true`. In `PlaybackInfo` the lines for `Audio` of the `DeviceProfile` count.
- **How loud.** `NormalizationGain` is by how many dB to change a song so that it is as loud as others (-18 LUFS), from its tags or as Home measured it (`later`, setting `loudness`); on an album it is that of the whole album, which its songs have as `AlbumNormalizationGain`. Missing: not known yet, play it as it is. An app takes the album's when songs of one album follow each other, else the song's own. It must not go over full scale: turn up only as far as the player has a limiter.
- **Without a gap.** The app gives its player the next song well before the end of this one. One that has to be made is asked for with `HEAD` on the same address when the song before it begins, then it is ready. Files that Home makes say exactly where the sound begins and ends (an edit list), so a player that heeds it leaves no gap; FLAC and Opus have none by themselves.
- **Hearts.** `POST` and `DELETE /UserFavoriteItems/<id>` work for songs, albums, artists, photos, books and audiobooks, `isFavorite=true` finds them. They are the records `love|` of home.md, which the apps can also write themselves.
- **How often.** Home counts how often each person heard a song: once when half of it or four minutes were heard, as the apps tell in `/Sessions/Playing...`; a jump to another place is not listening. `POST /UserPlayedItems/<id>` of a song counts one more, for what was heard without Home, and `DELETE` forgets it. `PlayCount` and `LastPlayedDate` in `UserData` say it, `filters=IsPlayed&sortBy=PlayCount&sortOrder=Descending` has the most heard first. It is the record `heard|` of home.md. Nothing is kept of guests.
- **Places.** Songs, photos and books write no `seen|`, and none of the music can be on a list: they would push the films out of what somebody watches. Audiobooks write `seen|` like a film.
- **An audiobook in several files** has `LectusParts`: `[{Id, Name, RunTimeTicks}]`, and each of them is a media source. `mediaSourceId=<Id>` plays that one, `Chapters`, `RunTimeTicks` and the place in `UserData` are those of the whole book. An app that tells a place in one file (`MediaSourceId` in `/Sessions/Playing...`) is understood.
- **`Latitude`, `Longitude`** are only in the answer for one photo by itself (`/Items/<id>`), never in a list.

### Reading

Apps have no reader for EPUB, PDF or CBZ of their own: Home takes a book apart and gives text and pages. All of it with 404 for whoever may not see the book.

- `GET /media/Items/<id>/Read`: `{Kind, Pass, Place?}` and, for an EPUB, `Parts` (how many letters each part has), `Chapters` (`[{Name, Part, At, Deep}]`, `At` is an anchor in the part or empty) and `Back` (read from right to left); for a PDF or CBZ `Pages` and `Back`. 409 with a sentence in `why` when the shop locked it or it is broken.
- `GET /media/Items/<id>/Read/<part>`: the pieces of one part: `[{kind, text: [{t, s, to}], deep, side, mark, src, wide, high, ids}]`. `kind` is `p`, `h1` to `h6`, `li`, `pre`, `img` or `hr`. `s` adds up 1 bold, 2 slanted, 4 raised, 8 lowered, 16 as typed, 32 small capitals. `to` is `[part, anchor]`, `ids` are the anchors that lead to a piece. What is empty is left out. Scripts, forms and anything from outside are not in it.
- `GET /media/Items/<id>/Read/page/<n>?width=&pass=` is a page of a PDF or a comic as a picture, the first is 0; `GET /media/Items/<id>/Read/picture?name=<src>&width=&pass=` a picture in an EPUB. They need no token but the `Pass`, which is for one person, one device and one book, until the end of the next day. Whether the person may still see the book is looked at each time.
- `POST /media/Items/<id>/Read` `{Part, At, Share}` keeps the place: the part or page, the letter in it, and how far in the whole book in thousandths. `DELETE /media/Items/<id>/Read` forgets it. It is the record `read|` of home.md, and stays away from the films somebody watches. `filters=IsResumable` finds books that were begun.
- `GET /media/Items/<id>/Save`: `{Url, Name, Size}` for a photo, a video or a book. `GET /media/Items/<id>/Save/<pass>/<name>` is the file itself as it is, without a token and good as long as a `Pass`.
- `/UserViews` says with `LectusKind` what sort of folder one is and with `LectusCount` how much of it this person can see; `lectusKind=photos` at `/Items` gives only what lies in folders of these sorts. `RecursiveItemCount` of a `PhotoAlbum` counts what is in it and in the albums inside it.
- A video among photos, or in a folder of home videos, that has no picture beside it gets one out of itself, two seconds from its start (`library/src/still.rs`).
- `LectusTaken` of a photo is the moment by the clock of its camera; `sortBy=PremiereDate` keeps to it within a day.

A PDF is drawn by [hayro](https://github.com/LaurenzV/hayro) (Apache-2.0 or MIT, in Rust alone). It adds about 6 MB to Home, and nothing to any app. Two pages at a time, none larger than 14 million dots, files up to 512 MB.

## Podcasts

A folder of the kind `podcasts` (`FolderKind::Podcasts`) belongs to Home: it writes the episodes there, as `<podcast>/2025-03-04 <title> [<first 8 of its number>].mp3`, and does not look at anything else in it. A folder cannot be changed from or to this kind. Which podcasts are followed stands in `settings.json`, who keeps an episode in `hand.jsonl`; with these two and the files all the rest is found again.

- **Items.** `Sort::Podcast`, and `Sort::PodcastEpisode` with the podcast as `parent`; `shelf.within(id)` has the newest first. An episode has no `files` until it was fetched, and then one with the same number as itself, so its place stays when it is cleared away and fetched again. `facts`: `about`, `date`, `minutes`, `season`, `number`, the author in `studios`, the cover of the podcast as `Poster`; `more.album` is the name of the podcast. Chapters are those in the file. Pictures of single episodes are not used.
- **Age.** An episode marked explicit has the age "18", and all of them when the podcast is marked. Those without a mark have no age.
- **Numbers** are made of the address at first and of the `guid`. They stay when the address changes, and also when a feed gives its episodes new names but the file, or the title and the time, are the same.
- **Following.** `add_podcast(folder, url, typed)` asks at once and gives the number, or a sentence for people; it can take half a minute. `add_podcasts(folder, opml)` takes an OPML file and gives how many are new; they are read in the background. `change_podcast(id, url, typed)`, `remove_podcast(id)` (its fetched episodes go too, also kept ones: ask first), `podcasts()` for admins.
- **`typed`** may only be true when an admin typed the address. Only then may it lead into the own network, and only to that host and port. Redirects, episodes, covers, moved feeds and lists never lead there otherwise. **An address may hold a key**: never show `podcasts()` to others than admins, and never log it.
- **How often.** Not more than once an hour, with `ETag` and `Last-Modified`; less when the feed says so (`ttl`, `sy:updatePeriod`, `Cache-Control`), when it has neither of the two tags (3 hours), or when it was quiet for a month (6 hours) or a year (a day). After errors 1, 2, 4 ... 24 hours, or as long as `Retry-After` says. After 410 not again. A feed that names a new address (`itunes:new-feed-url`), or whose server says it moved for good (301, 308), is followed there when there is a podcast; never from https to http, and back to the old one when the new one fails three times.
- **Fetching.** `fetch_episode(id)` each time one begins to play: it comes next, and is not cleared away for six hours. `episode(id)` says how far it is: `No`, `Waits`, `Comes {done, of}`, `Here`, `Failed(why)`. It plays when it is whole. One that broke off goes on where it was, when the server can do that and the file is still the same, for up to two days.
- **Keeping.** `keep_episode(id, who, on)`, `keepers(id)`, `forget_keeper(who)` when a person is taken out of the home.
- **Limits.** `podcast_newest` (0 at first, at most 20): so many of the newest of each podcast come by themselves. `podcast_most` (200) episodes and `podcast_gb` (20) in all: then those go first that came by themselves and nobody played, then what was played longest ago, never what somebody keeps. 1 GB of the disk always stays free. When that is not enough, `Failed` says so.
- New episodes are told with `Event::Added`; the first time nothing is.

For apps (`apps/home/src/media/podcasts.rs`), all with 404 `item` when the person may not see the episode:

- **Items.** A podcast is a `Folder` and an episode an `AudioBook` for apps made for Jellyfin. `LectusKind` says `Podcast` or `PodcastEpisode`, and `includeItemTypes` takes these two as well; a view has the kind of its folder there (`podcasts`). An episode has `SeriesId` and `SeriesName` of its podcast, and `LectusHere`: whether it was fetched. `/Items/Latest` has episodes only for that folder or that kind.
- `POST /Audio/<id>/Fetch` each time an episode begins to play, `GET` for how far it is: `{State, Done?, Of?, Why?}`, `State` being `no`, `waits`, `comes`, `here` or `failed`, `Done` and `Of` in bytes.
- `POST`, `DELETE /Audio/<id>/Keep`: for the person themselves, `{Kept}`; not for guests. `GET /Podcasts/Kept`: the items they keep.
- `PlaybackInfo` of an episode that is not here fetches it and waits up to 20 seconds, for apps that know nothing of this.

## On the disk

`library/` in the data folder: `settings.json` (folders, language, keys; mode 600), `index` (what is known; can be made again), `hand.jsonl` (what people said, a line for each change; the only thing here that cannot be made again), `moved.json` (numbers of files that were moved), `know/` (answers from outside, so that nobody is asked twice), `pictures/` (`own/` brought by people, `from/` fetched, `small/` made smaller), `words/` (subtitles people brought, which cannot be made again either), `podcasts/` (what the feeds said last, mode 600; can be made again), `timeline/`, `work/` (pieces of streams, emptied at the start). Beside `library/` is `tools/`, where Home puts an ffmpeg it fetched itself; the library uses the ffprobe there when the system has none.

## `/media`: what apps ask

The questions and answers are those of Jellyfin 12, as far as they are needed, so one client in each app speaks to all three. Base: `http://<home>/media`. A browser that is signed in asks the lists over its line as well, as whoever watches there: `home_ask` with `["GET", "/media/Items?…", null]` (`media::ask`). Only what is told as JSON; pictures, pages and files have addresses of their own.

- **Who.** The token of the device (home.md), as `Authorization: Bearer <token>`, `Authorization: MediaBrowser ..., Token="<token>"`, `X-Emby-Token`, or `?ApiKey=`, `?api_key=`, `?token=`. A user id is the `who` of a person; where an app wants 32 hex it is `1ec7a50000004000` and the `who` as 16 hex, and both are understood everywhere. Without a user id it is the person of the device, and for one that joined with a code nobody, so without limits. A device that signed in as somebody may only name that person; the admin's and those that joined with a code may name all. Home looks at the limits of who is named (ages, folders), whatever the app does itself.
- **Added to an item:** `LectusId`, `LectusFolder` (the id of its folder), `LectusFolders` (all folders it lies in, a show also those of its episodes, `LectusFolder` first: a list for a device of the whole home has all of them, one for a person only those they may see), `LectusEdition`.
- **Marks and awards** come when `fields` names them: `LectusMarks` (`[{From, Mark, Of, Votes}]`, each on the scale of its place; `Votes` 0 when not said) and `LectusAwards` (`[{Name, Year, Won}]`; `Year` 0 when not known), on every kind of item. Without any the field is left out.
- **Whom to thank**, on an item asked for alone, a person too: `LectusFrom` (those who know the facts, as they want to be named: `["Wikidata", "TVmaze (CC BY-SA)"]`) and `LectusCredits` (a line for each picture whose maker must be named: `"Poster: maker, licence, Wikimedia Commons"`, `"Backdrop of <show or album>: ..."` for one that is shown from above it, `"<person>: ..."` for a face). Only pictures this person may see; without any the field is left out. The TV shows them in the quiet line at the end of a title's page, and leaves out what is missing.
- **Added to a media source:** its `Id` is the number of the file; `LectusEdition`; `LectusFolder`, as a version may lie in another folder than the first one, also in a list with `fields=MediaSources`.
- **Views** (`/UserViews`) are the folders. Their `Id` is 32 hex made of the folder's own id, which is in `LectusFolder`; `parentId` takes both.
- **Pictures** (`/Items/<id>/Images/...`) need no token when their `tag` is right, as the `<img>` of a page and the pictures of an app are fetched without headers: only Home can make it, and it belongs to that one picture. Without a right tag the token counts as everywhere. They come in fixed sizes, the next larger than what was asked for.
- **Limits of a folder** (`<sid>:1`) hide its films and shows; `<sid>:2` hides only its shows.
- **A show in several folders** has the episodes of all of them, and an episode one source for each file. Whoever may not see a folder gets none of its episodes, files and pictures, and they are not counted either; `LectusFolder` is then the first folder they may see. This goes by the `userId`, so an app on a device of the whole home must say who watches when that person has limits. For a browser Home adds it to the address of what is played.
- **Order** is by name without "The" or "A" in front, which is what `SortName` says; `nameStartsWith` means the same.
- **Converting.** `PlaybackInfo` with a `DeviceProfile` says how each file plays: as it is, or with a `TranscodingUrl`, a list of pieces that are made while they are watched. `DELETE /Videos/ActiveEncodings?playSessionId=` or `/Sessions/Playing/Stopped` ends it. Subtitles come in the form that is asked for: `/Videos/<id>/<source>/Subtitles/<number>/0/Stream.vtt` (or `srt`, `ass`).
- **Without ffmpeg.** Home reads the first lines of mp4, m4v, mov, mkv and webm itself: how long, which picture, sounds and subtitles, no chapters. With the one program `ffmpeg` and no `ffprobe` it asks that one. So `SupportsDirectPlay` is right there, too, and `SupportsTranscoding` is false without ffmpeg. A file that nobody could read (no `MediaStreams`) is judged by its ending alone: `SupportsDirectPlay` is true when the `DeviceProfile` takes that kind of file. **The app then tries it and says so in words when it does not play**; it must not take the missing streams for a broken film. When an ffmpeg comes, all of these are read again.
- **When an app says nothing.** One that was killed or lost its network cannot say that it is over. Home puts a film away 45 seconds after the last question for it, and after 20 already when somebody else needs its place. A pause, or a player that has much in store, does no harm: the next question for a piece wakes the film up again. Apps say it all the same when they can: then the place is free at once.
- **Films in several files** (`cd1` and `cd2`, `part 1` and `part 2`) are one title: `RunTimeTicks`, `Size`, places, chapters and subtitles in letters are those of the whole. Its source has `LectusParts`: `[{Id, Name, RunTimeTicks}]`, and `SupportsDirectPlay` false: the `TranscodingUrl` is one list through all files, also for a device that could play each of them. An app that would rather go from file to file plays each `Id` as `mediaSourceId`; `GET /media/Videos/<id>/AdditionalParts` has all but the first, as Jellyfin does it. A place that an app made for Jellyfin tells for one file (`MediaSourceId`, or as `ItemId`) counts for the whole film; LectusPlay's own apps write `seen|` themselves, always with the place in the whole. `PartCount` is only there when Home has no ffmpeg, as then the files are the only way. `/v1/downloads` makes one file at a time: with the number of the whole film it answers 409 `{"why":"parts"}`, and the app asks for each `Id` of `LectusParts` as `file`. There are no small pictures for the timeline of such a film.
- `/Items` takes `includeItemTypes=Movie,Video` for films and what is only somebody's own, and `LectusEdition` may stand on a media source: the name of that version.
- `GET /System/Info/Public` says `"LectusPlay": "<version>"`.
- Places (`/Sessions/Playing...`, `/UserPlayedItems`, `/UserItems/.../UserData`, `/UserFavoriteItems`) become the records of home.md (`seen|`, `list|`). LectusPlay's own apps write those records themselves, and only tell Home what plays now; only places in audiobooks and podcasts are always kept by Home.

**Other apps.** Apps made for Jellyfin (Kodi, Swiftfin, Findroid, ...) can use Home when the admin switches "Other apps" on; it is off at first. Then signing in with a name and a password works there (`/Users/AuthenticateByName`; the password goes over the home network as with Jellyfin itself), or with Quick Connect, whose code is typed in LectusPlay under Your devices, and Home answers the call "Who is JellyfinServer?".

## What goes with a film, for apps

In `apps/home/src/media/around.rs`:

- `GET /Items/<id>/ThemeMedia`, `ThemeSongs`, `ThemeVideos`, and `GET /Items/<id>/Intros`: as with Jellyfin, empty while `themes` or `before` is off, and only what the person may see. A theme is no special feature.
- `POST /Videos/<id>/Subtitles?mediaSourceId=` `{Data, Language, Name, IsForced}` brings a subtitle (SRT, ASS or VTT as base64), `DELETE /Videos/<id>/Subtitles/<Index>` takes one away that was brought. For everybody without limits, as all see it; others get 403 `own`.
- The `Name` of a media source is its edition and label ("Director's cut 4K"), or the name of the file when it has neither.

## `/v1/library`: what the admin does

For the admin's devices and those that joined with a code; others get 403 `{"why":"own"}`. In a browser the same goes over the line as `home_ask`: `["GET", "/v1/library", null]`. All bodies and answers are JSON.

| Call | What |
|---|---|
| `GET /v1/library` | `{folders:[{id,name,path,kind,there,count,fixed}], scan:{on,folder,done,of,since,last,words}, counts:{movies,shows,episodes,videos,extras,collections,artists,albums,songs,photos,books,audiobooks,podcasts,unsure}, settings:{language,country,outside,nfo,tmdb,others,sets,themes,before,podcast_newest,podcast_most,podcast_gb}}` (`tmdb` only says whether there is a key). While titles are looked up, `scan.done` and `scan.of` count the films and shows of the library, and without a key `scan.words` is a whole line: "312 of 900 looked up, slow without a key" |
| `GET /v1/library/places?path=` | `{path, up, folders:[{name,path}]}`: folders of the computer, to choose from |
| `POST /v1/library/folders` `{name,path,kind}` | adds one. `kind`: `films`, `shows`, `mixed`, `home`, `music`, `photos`, `books`, `audiobooks`, `podcasts` |
| `PUT`, `DELETE /v1/library/folders/<id>` | changes or takes away; no file is ever touched |
| `POST /v1/library/scan` `{folder?, all?}` | looks now; `all` reads every file again |
| `PUT /v1/library/settings` | any of the settings; `tmdb` is the key, `""` takes it away; 400 `{"why":"key"}` when TMDB does not know it |
| `GET /v1/library/unsure` | `{items:[{id,kind,name,year,picture,file}]}`: nothing was found, or it is not sure |
| `GET /v1/library/match/<id>?q=&year=` | `{found:[{from,key,name,year,about,picture}]}` |
| `POST /v1/library/match/<id>` `{from,key}` | this is it; `{"from":"none"}`: none of them, and never asked again; `{"from":""}`: look anew |
| `GET /v1/library/item/<id>` | everything that is known, with `from` for each field, and its files |
| `PUT /v1/library/item/<id>` | the layer `hand`: `{name,original,sort,year,date,about,tagline,genres,tags,age,people,edition:{<file>:""},...}`; `null` takes a field back |
| `GET /v1/library/pictures/<id>?kind=` | what there is to choose from; `PUT` `{kind,url}` chooses, `{kind,data}` brings one (base64) |
| `POST /v1/library/join` `{ids:[]}`, `POST /v1/library/part` `{id, files?}` | several entries are one film, or one is several; with `files` (their `id`) only these leave it. `joined` of an item says that several shows were put together |
| `GET`, `POST /v1/library/collections`; `PUT`, `DELETE .../<id>` | `{name, items:[ids], about, picture}` |
| `GET /v1/library/podcasts` | `{podcasts:[...]}`: what is followed, with addresses that may hold a key |
| `POST /v1/library/podcasts` `{folder?, url}` or `{folder?, opml}` | follows one, `{id}`, which can take half a minute; or all of an OPML file (its text), `{new}`. Without `folder` the first one for podcasts |
| `PUT`, `DELETE /v1/library/podcasts/<id>` | `{url}` is its new address; or no longer follows it, and its episodes are deleted |

## `/v1/converter` and `/v1/quick`

For the admin, as `/v1/library`; also as `home_ask`.

| Call | What |
|---|---|
| `GET /v1/converter` | `{tools:{version,probe}, settings, report, testing, getting:{on,part,words}, going:[...]}`: which ffmpeg (null for none), what the last test found, whether one is fetched now and how far (0 to 1), and what is converted now |
| `PUT /v1/converter` | any of the settings: `hardware`, `device`, `most_at_once`, `most_away` (bits a second for who comes through Tailscale or by the address from outside; 0 is as good as it can be; a device that asks for less gets less, and when Home cannot make a film smaller it goes as it is), `software_threads`, `tone_map`, `hevc`, `draw_styled`, `quality`; and for what is made ahead of time `later` (`night`, `quiet`, `never`), `timelines`, `chapters`, `marks`, `loudness`, `later_gb`; `loads_gb` is the room for smaller files for downloads |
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

## Made ahead of time

While nothing is converted for anybody, `Later` (`apps/home/convert`) makes small pictures for the timeline (320 wide, one for every ten seconds, 100 on a sheet), one for each chapter (480 wide), and finds intros and credits. One file at a time, with what others leave over; it begins after a quiet minute, stops at once when somebody plays, and goes on where it was, also after a restart. What was added in the last two days is done whenever it is quiet, everything older only from one to six at night by the clock of the computer (`TZ` in Docker), so that a large library does not make a home server loud for days (`night`, the default). `quiet`: all of it whenever it is quiet. `never`: nothing. Pictures end at `later_gb` (10), marks do not. What did not work is tried again after a day, a week, and then each month; a file that is not there, after an hour.

It is all in `library/later/<first two>/<number of the file>/` and can be made again: `kept.json`, `0.jpg`, `1.jpg`, ... (sheets), `c0.jpg`, ... (chapters), `heard` (the sound of the beginning and the end in few bits, so a new episode does not mean hearing the whole season again).

In `apps/home/src/media/later.rs`:

- **The list** goes to `Later` after the start and after a new shelf, at most once a minute: each season with its episodes in order, every film and video alone, the newest first. Another version of an episode is alone, too. Songs are only heard for how loud they are. No photos or extras. What is missing in the list is thrown away after a week.
- **It waits**, too, while folders are looked through and while anybody plays something, also when nothing is converted for them.
- **Marks** it found go into the library as `by: "found"`; what a person set or what the file says stays.
- **What apps ask**, as with Jellyfin, only for files the person may see:
  - an item with `fields=Trickplay` (and one asked for alone) has `"Trickplay": {"<file>": {"320": {"Width", "Height", "TileWidth", "TileHeight", "ThumbnailCount", "Interval", "Bandwidth"}}}`, or no such field while there is none. `TileWidth` and `TileHeight` count pictures on a sheet, `Interval` is in milliseconds;
  - `GET /Videos/<id>/Trickplay/320/<n>.jpg?mediaSourceId=<file>` is a sheet. When there is none yet: 404, and that film comes next;
  - `GET /Videos/<id>/Trickplay/320/tiles.m3u8?mediaSourceId=<file>` is the list of the sheets, for apps made for Jellyfin;
  - `Chapters[n].ImageTag` when there is a picture, and `GET /Items/<id>/Images/Chapter/<n>?tag=` gives it, without a token when the tag is right.
- **For the admin**: `later` in `GET /v1/converter`: `{key, what, left, waits, bytes}`. `what` is `marks`, `pictures` or `loudness`; `waits` says why nothing happens: `never`, `night`, `busy`, `ffmpeg`, `full`, or `""`.

## `/v1/downloads`: films to take along

Three sizes, asked once: `best` is the film as it is at home, `good` looks the same on a phone (1080 lines, some 4 GB for two hours), `small` is for a long trip (480 lines, some 1.4 GB; 720 where HEVC may be made: at so few bits an H.264 picture of 720 lines is full of blocks in everything that moves). When the device plays the file itself nothing is made for `best`, and nothing for the others either when the file is hardly larger. Everything else becomes one mp4 that begins at once, with all sounds and all subtitles that are text; subtitles that are pictures are drawn into it when they are chosen.

Home makes one after the other, each once however many devices want it. While something is converted for somebody who watches, it stands still and then goes on. When Home ends in the middle that file begins anew. It is thrown away three days after every device has it, two weeks when nobody fetched it, and earlier when `loads_gb` (50) is full, but never before those who wait have it. While its last step runs a file needs its room twice.

They are for every signed-in device, for itself only, and only for files the person may see; not in a browser and not for apps made for Jellyfin. A device of the whole home says who asks, with `?userId=` as in `/media`. When somebody may no longer see a film, it leaves the list and its file is not given any more. A device that leaves the household wants nothing any more.

| Call | What |
|---|---|
| `POST /v1/downloads/sizes` `{item, file?, profile}` | `{sizes:[{size,bytes,same}]}`, always all three; `bytes` is about so many; `same`: the file of the library itself. `profile` is the `DeviceProfile` of `PlaybackInfo` |
| `POST /v1/downloads` `{item, file?, size, profile, sound?, subtitle?}` | asks for one and gives it, as below. Asking again for the same gives the same; one that failed begins anew |
| `GET /v1/downloads` | `{list:[{id,key,size,state,part,before,waits,bytes,words}]}` of this device, in their order |
| `GET /v1/downloads/<id>/file` | the mp4, with `Range` and an `ETag` (the `id`), so a broken download goes on |
| `POST /v1/downloads/<id>/had` | the device has all of it |
| `DELETE /v1/downloads/<id>` | the device does not want it any more |

- `state`: `waits`, `making`, `ready`, `failed` (`words` says why). `part` is 0 to 1, `before` how many come first. `waits` says why it stands still: `busy` (somebody plays), `full`, `away` (the film is not there, tried again every ten minutes), `ffmpeg`, or `""`.
- An empty `id` with `ready`: take the file of the library itself, `GET /Items/<item>/Download?mediaSourceId=<file>`.
- 400 `{"why":"..."}` with the words of Home when there is no room for it at all or too many wait.

The admin sees all of them in `loads` of `GET /v1/converter`. `sound` and `subtitle` are the numbers of the streams (`Index`), `item` and `file` those of `/media`. The calls are in `apps/home/src/media/loads.rs`, the work in `Loads` (`apps/home/convert`); `Later` waits by itself while a file is made.

### On the device

`apps/core/src/loads.rs` is the queue of phones, tablets and computers, for films of Home, of media servers and of TV services. It knows nothing of the system: the clock, the network, the room, who may see what and how far somebody is come in through `LoadWorld`. `work` does what can be done now and says when to look again, so it fits an app that is open (`run`) and a turn in the background. It may be killed at any moment.

- **Fetching.** One film after the other, those that somebody asked for before those that come by themselves. A break goes on with `Range` from what is safe on the disk (every 8 MB). The `ETag` (or `Last-Modified`) and the length have to be the same as at the beginning, and are asked for once more at the end: another one begins anew. An MP4 or MKV also has to be whole by its own parts. Home gives every file an `ETag` of its time and size.
- **What cannot come.** What answers with a playlist or a page (streams, protected films), and what a media server does not let somebody take (`CanDownload`, 403). It says so in words.
- **Songs.** They come through the same queue, but always as the file of the library itself, so Home has nothing to make. Of the page only the cover is kept, one file for a whole album. The queue does not look into what the app writes with a song (`LoadSong`): its album, its playlists and its words let the same pages work without Home. When Home is back, the app tells it what was heard, takes a changed playlist over, and removes songs this person may not hear any more. A song never goes by itself because it was heard.
- **What comes along.** The page as it was: story, people with 24 faces, marks, awards, chapters, the pictures of the timeline, the intro, poster and wide picture, subtitles that lie beside the film. All are files, and no address and no key is kept.
- **One place.** `<chosen folder>/LectusPlay-<6 hex of this queue>/<id>/film.*` and `page.json`, pictures in `more`, with a `.nomedia`. Another folder may be chosen at any time: each file is copied, read again and only then taken away, and until then it plays from where it was. A card that is not there loses nothing (`waits` is `place`).
- **Rules.** Only over Wi-Fi or cable; no more than so many GB; 1 GB stays free on the device; seen ones go ten minutes after the end, for each person alone, and never while somebody watches; after so many days when the owner wants that. Of a show the next ones by themselves: from the one somebody is in, or the one after the last they saw; those that are no longer among the next and were never begun go.
- **Whose they are.** Two people who want the same film share the file, each has it only in their own list. Limits count at every look, also without a connection. When Home says that a person or this device is gone, the app calls `people` or `without`, and their files go; what plays at that moment goes when it ends.
- **While an iPhone sleeps** an app may do nothing, but the system fetches whole files for it (URLSession). `hand_over` gives it every file that lies ready, with what is already here (`Range`, `If-Range`), and the queue leaves those alone; `handed` says what the system still has, and `taken` adds what it brought, after the same looks at tag, length and kind. Films of TV services are never handed over, for they count screens, nor what Home still makes.
- **Places.** Those of Home are records (home.md): written with their own time, and the later one wins when the device is back. A media server is told what happened meanwhile, unless it knows something later.

## What `folder|` limits mean

The groups of a person's limits (home.md, Admin) for this service are its folders: `groups: {"<sid>:1": {"mode":"not","ids":["<folder id>"]}}`.
