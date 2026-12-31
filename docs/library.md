# The library of LectusPlay Home

How Home knows films, shows, music and the rest, and how apps ask for them. [home.md](home.md) says how devices join and keep together; this is about what they watch.

## Parts

| Where | What it does |
|---|---|
| `apps/home/library` | folders, names, NFO, what is in a file, the index, edits, pictures |
| `apps/home/know` | asks outside: TMDB (with the owner's key), TVmaze, Wikipedia and Wikidata. Knows nothing of files |
| `apps/home/convert` | decides how something plays on a device, runs ffmpeg, makes the pieces of a stream |
| `apps/home/src/media` | `/media`: the questions of apps |
| `apps/home/src/admin` | `/v1/library` and the other calls of the admin |

None of it is in the small Home of a phone or a TV. A device that is the home without a library says so (`"library"` is missing in `hello`), and apps use `/v1/films` as before.

## Numbers

- A folder has an id: `films` for the one given with `--films`, otherwise 8 hex, made once.
- A file is the first 32 hex of SHA-256 of its way inside its folder, with `<folder id>/` in front unless the folder is `films`. The first 16 are the number 0.3.0 gave it, so every place in a film is found again. A film is called by the number of its first file; each of its files leads to it.
- A file that was moved or renamed keeps its number: it is known again by size and time (and by its place on the disk where the system says it).
- A show is 32 hex of its folder and name, and also has the name 0.3.0 gave it (`LectusId`: its tidy name, `names::same`, with `-<year>` when two have the same). An app uses `LectusId` as the `xid` of a show when it is there, and the first 16 hex for everything else.
- Every call takes any of these: 32 hex, 16 hex, 32 hex with hyphens, or the `LectusId`.
- The service is still `folder` with the `sid` of `folder\n<home id>`.

## Where a fact comes from

Four layers, the first that knows something wins: `hand` (what somebody typed), `nfo`, `outside` (know), `name` (the file). They are kept apart, so a change by hand can be taken back, and looking outside again never touches what a person wrote. Pictures: `hand`, beside the file, outside, a still of the film.

Nothing is sent outside but a name and a year. A folder of the kind `home` never asks outside. The owner can switch it off for all.

## On the disk

`library/` in the data folder: `settings.json` (folders, language, keys; mode 600), `index` (what is known; can be made again except the layer `hand`, which is also in `hand.jsonl`), `pictures/` (fetched, and made smaller), `timeline/`, `work/` (pieces of streams, emptied at the start).

## `/media`: what apps ask

The questions and answers are those of Jellyfin 12, as far as they are needed, so one client in each app speaks to all three. Base: `http://<home>/media`.

- **Who.** The token of the device (home.md), as `Authorization: Bearer <token>`, `Authorization: MediaBrowser ..., Token="<token>"`, `X-Emby-Token`, or `?ApiKey=`, `?api_key=`, `?token=`. A user id is the `who` of a person; where an app wants 32 hex it is `1ec7a50000004000` and the `who` as 16 hex, and both are understood everywhere. Without a user id it is the person of the device, and for one that joined with a code nobody, so without limits. A device that signed in as somebody may only name that person; the admin's and those that joined with a code may name all. Home looks at the limits of who is named (ages, folders), whatever the app does itself.
- **Added to an item:** `LectusId`, `LectusFolder` (the id of its folder), `LectusEdition`.
- **Added to a media source:** its `Id` is the number of the file; `LectusEdition`.
- **Views** (`/UserViews`) are the folders. Their `Id` is 32 hex made of the folder's own id, which is in `LectusFolder`; `parentId` takes both.
- **Pictures** need no token when their `tag` is right: only Home can make it, and it belongs to that one picture. Without a right tag the token counts as everywhere. They come in fixed sizes, the next larger than what was asked for.
- **Limits of a folder** (`<sid>:1`) hide its films and shows; `<sid>:2` hides only its shows.
- Pictures (`/Items/<id>/Images/...`) need no token when they come with their `tag`, as with Jellyfin: the `<img>` of a page and the pictures of an app are fetched without headers.
- `GET /UserViews` gives the folders, each with its `LectusFolder` and its name.
- `/Items` takes `includeItemTypes=Movie,Video` for films and what is only somebody's own, and `LectusEdition` may stand on a media source: the name of that version.
- Without a `userId` it is whoever the device belongs to; a device of the whole home then gets everything.
- `GET /System/Info/Public` says `"LectusPlay": "<version>"`.
- Places (`/Sessions/Playing...`, `/UserPlayedItems`, `/UserItems/.../UserData`, `/UserFavoriteItems`) become the records of home.md (`seen|`, `list|`). LectusPlay's own apps write those records themselves, and only tell Home what plays now.

**Other apps.** Apps made for Jellyfin (Kodi, Swiftfin, Findroid, ...) can use Home when the admin switches "Other apps" on; it is off at first. Then signing in with a name and a password works there (`/Users/AuthenticateByName`; the password goes over the home network as with Jellyfin itself), or with Quick Connect, whose code is typed in LectusPlay under Your devices, and Home answers the call "Who is JellyfinServer?".

## `/v1/library`: what the admin does

For the admin's devices and those that joined with a code; others get 403 `{"why":"own"}`. In a browser the same goes over the line as `home_ask`: `["GET", "/v1/library", null]`. All bodies and answers are JSON.

| Call | What |
|---|---|
| `GET /v1/library` | `{folders:[{id,name,path,kind,there,count,fixed}], scan:{on,folder,done,of,since,last,words}, counts:{movies,shows,episodes,videos,extras,collections,unsure}, settings:{language,country,outside,nfo,tmdb,others}}` (`tmdb` only says whether there is a key) |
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

## What `folder|` limits mean

The groups of a person's limits (home.md, Admin) for this service are its folders: `groups: {"<sid>:1": {"mode":"not","ids":["<folder id>"]}}`.
