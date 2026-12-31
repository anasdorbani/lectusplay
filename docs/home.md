# LectusPlay Home: how devices stay together

A small program on a computer that is always on at home (a server, a NAS, a Raspberry Pi). Every LectusPlay on the home network keeps its progress, lists, services and settings there. Nothing leaves the house, there is no account. A device works without it and catches up when it is back.

## Finding it
HTTP on port **18333**. A device asks `GET /v1/hello` at every address of its own /24 (unicast, at most 64 at a time, 500 ms each), or at an address somebody typed (also a Tailscale one).
`{"app":"lectusplay-home","v":1,"id":"<16 hex>","name":"LectusPlay Home","new":true,"now":<ms>}`; `new` while nobody is there: no device has joined and there is no login. `now` is its clock.

## Joining
`POST /v1/join {"code":"482913","device":{"id":"<16 hex, made once>","name":"MacBook","kind":"tv|computer|phone|tablet|browser"}}` gives `{"token":"<64 hex>"}`.
- The very first device needs no code, as long as there is no login either. Every later one needs a code: a joined device asks `POST /v1/code`, gets `{"code":"482913"}` and shows the six digits, good for 5 minutes and one use. Five wrong codes end the code. A wrong or old code: 403 `{"why":"code"}`.
- **Without typing, a new phone or tablet:** a joined device shows a QR code next to the digits. `POST /v1/code` also gives `"key":"<32 hex>"`, which joins like the code does (`{"key":...}` in `/v1/join`), one use, same 5 minutes; whichever of the two is used ends both. It gives `"at":"192.168.1.20:18333"` as well (and so does `/v1/ask`): where a phone finds Home, never localhost. The QR holds `http://<at>/j#<key>`. The phone's own camera opens that page, which opens the app at once through `lectusplay://join?at=<home>:18333&key=<key>` (and has a button for it, and one line for a phone without the app). The part after `#` never reaches Home or a log. The app joins and is done, no question.
- **Without typing, a new TV or computer:** it cannot scan, so it shows the QR code itself. `POST /v1/ask {"device":{...}}` (no token) gives `{"ask":"<16 hex>","secret":"<32 hex>","match":"47"}`, good for 5 minutes; 409 `{"why":"new"}` while Home is `new` (then it simply joins), 429 when there are too many. The QR holds `http://<at>/a#<ask>`, which opens the app of a phone that has joined: `lectusplay://allow?at=...&ask=...`. The app gets the device's name and its two digits from `GET /v1/ask/<ask>` with its token (404 when it is over), and shows them, "Let it in" or "No": `POST /v1/ask/<ask> {"ok":true}` with its token. The new device waits with `GET /v1/ask/<ask>?secret=<secret>` (answers at once or after at most 25 s): `{"state":"wait|yes|no|old","token":"..."}`; the token is given once.
- The same question also appears by itself on every joined device whose app is open: `GET /v1/wait` answers `"asks":[{"ask","name","kind","match"}]` as soon as there is one. A device adds the ones it knows, `&known=<ask>,<ask>`: Home answers at once when the open asks are not exactly those, so the question also goes away when somebody else answered it. So whoever has LectusPlay open anywhere just presses "Let it in". A device that said no is not asked again for that `ask`; at most 3 asks wait at a time, 10 an hour from one address.
- Who has joined is news for the others: `GET /v1/wait?...&came=` (empty: from now on; later `&came=<last>` of the answer before) also gives `"came":[{"id","kind","name"}],"last":<n>`, and answers at once when there is somebody. Only a device that was not there before counts, never the one that asks, and nobody older than two minutes. Without `came` in the question the answer has neither, so older apps see nothing new; an older Home ignores it, and then nobody is told.
- The digits stay as the way for everything else, behind "Type a code".
- All other calls carry `Authorization: Bearer <token>`. An unknown token: 401, the device is no longer joined and says so.
- `GET /v1/devices` gives `[{id,name,kind,seen}]` (`seen` ms), `DELETE /v1/devices/<id>` lets one go.

## Signing in with a name and a password
A login belongs to one person. The password never leaves the device, not even inside the house.
- `salted = PBKDF2-HMAC-SHA256(password, salt, rounds)`, `key = HMAC-SHA256(salted, "Client Key")`, `stored = SHA-256(key)`. Home keeps `{name, salt, rounds, stored}` for a person: from these nobody can sign in. 100,000 rounds, 16 bytes of salt, everything in hex. The password is taken as UTF-8 in NFC, at least 6 characters; names are compared without case and without spaces around them.
- `POST /v1/login {"name":"Sam"}` gives `{"nonce":"<32 hex>","salt":"<32 hex>","rounds":100000}`, good for 60 s and one use. A name nobody has gets a made-up salt, always the same one, so an answer never tells who lives here.
- `POST /v1/login/<nonce> {"proof":"<64 hex>","device":{"id","name","kind"}}` with `proof = key XOR HMAC-SHA256(stored, nonce + device.id)` (the two as text one after the other, `stored` as its 32 bytes) gives `{"token":"...","who":"<id of the person>"}`. Wrong: 403 `{"why":"login"}`. After 5 wrong ones for a name, or 20 from one address, within 5 minutes: 429 `{"wait":<seconds>}`, for both calls and also for names nobody has. A right one ends the count of its name. Every nonce is over after one try, right or wrong.
- The device has joined then, exactly like with a code, and opens as that person without their PIN.
- `PUT /v1/logins/<who> {"name","salt","rounds","stored"}` makes or changes a login (409 `{"why":"name"}` when somebody else has the name), `DELETE /v1/logins/<who>` takes it away, `GET /v1/logins` gives `[{"who","name"}]`. A device that signed in as somebody who is not an admin may only change that person's own; one that joined with a code may change all, after the app asked for the admin's PIN. Otherwise 403 `{"why":"own"}`. Who the admin is comes from the records `person|<who>`. When a person is removed (`v: null`), their login goes too.
- `POST /v1/setup {"name","salt","rounds","stored","device":{...}}` makes the first account while Home is `new`, later 403 `{"why":"own"}`: the person with that name as the admin (`0`, or the `who`, `face` and `color` that an account made on a device brings along, all optional), the login, and `{"token","who"}` for the device that asked.
- `PUT /v1/logins/<who> {"name"}` alone changes the name of a login and keeps its password.
- Forgotten: `lectusplay-home password NAME` on the computer of Home asks for a new one and leaves `new-password` (the same four values, never the password) in the data folder; the running program takes it up at the next sign-in. Or a device that is in lets the browser in (`/v1/ask`).
- `hello` has `"logins":true` as soon as there is one, and `"web":true` when LectusPlay itself opens at `/` in a browser. The first device on a new Home joins without a code and then makes the login of the admin; that can be skipped. On a Home nobody has joined there is nobody to sign in as: the app says so (`new` in `hello`) and joins without a code.

## The web app
On a computer Home gives LectusPlay itself to any browser: the same app as on the devices, built for the web (`apps/pack/web.sh`) and packed into the program. `hello` then says `"web":true`. A Home on a phone, a tablet or a TV has no web app; there `/` is the download page.

| Address | What it is |
| --- | --- |
| `/` | the app. A TV's browser gets the button that installs the TV app |
| `/get`, `/get/<file>` | the download page and its files |
| `/web/in`, `/web/out`, `/web/me` | trades the token of a sign-in for a cookie, ends it, says who is in |
| `/web/line` | one WebSocket for all questions and answers: the lists, the records, the devices |
| `/web/p/…`, `/web/t/…`, `/web/font/…` | pictures, subtitles and fonts, fetched by Home |
| `/web/s/<ticket>/…` | what plays: `play.<end>` as it is, `what` is in it, `why` it stopped, `as/<sound>/<ms>/<number>` and `live/<sound>` with another sound |
| `/web/qr` | a code to scan |

A new Home begins with "Create your account"; that person is the admin. Everybody else signs in with their own name and password, or is let in by a device that is in.

**Who may do what.** Home decides it for every call; that the page also hides it is only for looks.
- A browser is known by a cookie that no page can read (`HttpOnly`, `SameSite=Strict`). It is a device of kind `browser` in "Your devices". The admin removes it there, and it is signed out at once.
- The admin changes people, services and devices. Anybody else gets their own records and those they need to see, only the services they may see, with their age limit already applied, and changes only what is their own.
- The login of a TV service never reaches a browser, not even the admin's. The page sees that there is one, and may write a new one.
- A browser never names an address. It asks for a title and gets a ticket, which works for that browser only and ends 12 hours after its last use. Home fetches only what its own lists and their playlists lead to. Into the home network that is nothing but the services themselves; on the computer of Home, only at their very port.
- A call with an `Origin` is refused unless that is the address it was asked at, and that address is one only a home network has (an address of the network, a name without a dot, `.local`, `.lan`, `.home`, `.internal`, `.home.arpa`, `.ts.net`).

**What plays.** The browser plays films itself, HLS with hls.js, and channels (MPEG-TS) with mpegts.js; both come with the app. Browsers do not know every sound: AC-3, E-AC-3, DTS, TrueHD and MP2 are common on TV services. Home reads what is in a film or channel before it plays. When the browser does not know the sound, Home lets ffmpeg make AAC of it and leaves the picture of a service as it is: one ffmpeg for each film that plays, four for one browser and twelve in all, and it ends when the viewer leaves. The Docker image has a full ffmpeg in it, with the drivers for the graphics chips of Intel and AMD. Elsewhere Home takes the one that is installed (`HOME_FFMPEG`, beside the program, or `PATH`), and for its own library also one that the admin let it fetch, in `tools` in its data folder. Without one the picture plays, and the page says that this browser can't play the sound but the apps can. What the browser cannot show from a service (HEVC in many, MPEG-2 in all) plays in the apps. Films of its own library Home converts whole, picture and sound, for every device that needs it ([library.md](library.md)).

**Memory.** The lists are loaded when the first browser comes and let go five minutes after the last one left. `tests/web_app_test.py` and `tests/web_play_test.py` try all of it in Chromium.

## Installing it, and the apps from it
- One program without anything around it, for Linux, Windows and macOS: `lectusplay-home` runs it, `lectusplay-home install` lets it start with the computer (a systemd user unit, a LaunchAgent, or the Run key of the Windows user), `remove` ends that, `status` tells. Or Docker. The app on a computer has it built in too: Settings, Your devices, "Use this computer as the home"; it then runs while the app is open, on the same port, and this device joins it at `127.0.0.1`. When another program has the port, it says so and stays off. Data: `~/.local/share/lectusplay-home`, `~/Library/Application Support/LectusPlay Home`, `%LOCALAPPDATA%\LectusPlay Home`, `/data` in Docker; the one inside the app is in the app's own data.
- `GET /get` is the page "Get LectusPlay" for any browser: one button for the device that looks at it, the other apps below, and the three steps for a TV. On a Home without the web app `/` is this page too. A TV's browser gets one big button at `/`. The files come from the folder `apps` in the data folder when they are there (`GET /get/<file>`), otherwise from the newest release on GitHub (302). Only the names below are ever served. A small text file `version` beside them, such as `1.0`, is shown with the size. "I have it already" on a phone is `lectusplay://join?at=<home>` without a key, which only opens the app.
- Names never change: `LectusPlay-TV.apk`, `LectusPlay-Android.apk`, `LectusPlay-Mac.dmg`, `LectusPlay-Windows.exe`, `LectusPlay-Linux.AppImage`, `LectusPlay-iPhone-unsigned.ipa`, `lectusplay-home-linux-x64`, `-linux-arm64`, `-macos`, `-windows.exe`.

## Keeping together
`POST /v1/sync {"since":<rev>,"set":[{"k":"...","t":<ms>,"v":{...}|null}]}` gives `{"rev":N,"now":<ms>,"set":[...]}` with every record newer than `since` that this call did not bring itself. `v: null` is a removal.
- One record, one winner: the later `t`; if equal, the greater JSON text of `v` (null is smallest). Server and devices use the same rule, so order does not matter. That text has its names sorted, no spaces, and only `"`, `\` and control characters escaped; it is compared as UTF-8. Numbers are whole.
- `t` is the device's clock put right by `now` of the last answer (`hello` has it too), and always later than the `t` of the record it replaces. The server lowers a `t` that is more than 60 s ahead to its own time, and then gives that record back; a device takes a record that comes back from the call that brought it as it is.
- With a library, `hello` has `"library":true` ([library.md](library.md)). `GET /v1/wait?...&library=<rev>` then also gives `"library":<rev>`, the number of the shelf as it is now, and answers at once when it is not the one in the question; `&library=0` asks for the first one. Every other number means that films came, went or are known better, so the lists are read again. Without `library` in the question the answer has none. A browser gets `["library",<rev>]` on its line.
- `GET /v1/wait?since=<rev>` answers `{"rev":N}` as soon as something is newer, at the latest after 25 s. A device keeps one open while its app is in front, and syncs when it answers. After a change it syncs within 2 s; while a film plays, every 10 s and when it stops.
- Up to 2,000 records or 2 MB a call, both ways; `more: true` in the answer means ask again from its `rev`. A `since` that Home never reached (its data was put back from a copy) counts as 0; a device that sees a `rev` below its own sends everything again.
- The first join merges: both sides keep everything, the rule above decides where both have the same record. What has no time of its own on the device (a service, a heart) gives way to what Home has, and counts as new where Home has nothing or a removal.

## Records
`sid` names a service on every device: the first 16 hex of SHA-256 of `xtream\n<user>\n<password>`, `m3u\n<address>`, `jellyfin\n<server id>\n<user id>` (Emby too), `folder\n<home id>` or `link`. It is worked out once and kept with the service, so a changed password does not change it.
A title is `<sid>:<kind>:<xid>`, kind 0 channel, 1 film, 2 show, exactly as `service:kind:xid` on the device with the number of the service replaced. `who` is the person: `0` at first, everybody after that a random whole number (1 to 2,147,483,647) made once, so that two devices never give the same one to different people. A device takes people first, then services, then the rest.

| Key | Value |
| --- | --- |
| `service|<sid>` | `{type, name, addresses[], user, pass, url, guide, on}` |
| `person|<who>` | `{name, face, color, kids, admin}`; exactly one person is `admin` (nobody marked: `0`; two marked after a merge: the smaller `who`), and the admin cannot be removed, only hand it over; `face` and `color` are names from `design/brand/faces.json` (an unknown or missing one: the entry at the person's id modulo the length); a device that gets a record without `face`, `color` or `admin` keeps what it has and says it again; `v: null` removes the person and what is theirs |
| `limit|<who>` | what the admin set for a person, see Admin; none for the admin |
| `pin|<who>` | `{salt, hash}`, hex: PBKDF2-HMAC-SHA256 of the PIN, 100,000 rounds, 16 bytes of salt, 32 bytes long; `v: null` is no PIN |
| `used|<who>|<date>|<device>` | `{min}`: minutes watched on that day (`2027-01-16`, local) on that device, for the daily limit; the sum of all devices counts. Dropped after 7 days |
| `more|<who>|<date>` | `{min}`: extra minutes the admin gave that day; they lengthen the daily minutes and also move `until` of that day |
| `seen|<who>|<title>` | film: `{name, year, icon, pos, len, done, ver}`; seconds, `ver` is the title of the version played |
| `seen|<who>|<title>|<season>x<number>` | episode: the same, with `name`, `year` and `icon` of the show, and `{show, ep, sub}`: the title of the show, the service's own number of the episode, its name without "S1 E2" |
| `list|<who>|<title>` | My list and favourite channels: `{name, year, icon}` |
| `play|<who>|<id>` | a playlist: `{name, items, t}`, `<id>` is 16 hex; `items` are titles in their order, an episode as `<title>\|<season>x<number>`; `t` is when it was made |
| `bell|<who>|<tmdb id>` | a film that is not in any list yet and the person wants to be told about: `{name, date}`, the date as `2027-01-16`; `v: null` when the bell is off or the film was seen to have come. Belongs to "my list" |
| `last|<who>` | the last channel: `{title, name}` |
| `set|<name>` | a setting that means the same everywhere: `{v}`, a text |

### Admin
The first person is the admin. Only the admin adds, changes, switches or removes services, adds and removes people, lets devices in, and sets limits. `limit|<who>` is
`{services, groups, age, unrated, minutes, until, record, settings}`; a missing field means no limit:
- `services`: list of `sid`; missing = all, also ones added later.
- `groups`: `{"<sid>:<kind>": {"mode": "only"|"not", "ids": ["<category id>", ...]}}`. `not` hides these and shows new ones, `only` shows these and hides new ones ("New groups: hidden until you allow them").
- `age`: highest age (0, 7, 12, 16, 18). A title with a known higher age is hidden. `unrated: false` hides titles whose age is not known (they are shown otherwise; the page says how many are unknown). Categories marked adult are always hidden with an `age` under 18.
- `minutes` a day and `until` (`"20:30"`, watching ends then and starts again at 06:00).
- `record`, `settings`: `false` takes recording, or everything in Settings but the person's own look, subtitles and picture.
- A person with `kids: true` starts with `{"age": 12, "record": false, "settings": false}`.
The device keeps to the limits, in every list, search, suggestion, Home row, history, player (next channel, versions, episodes) and phone remote; Home only passes them on. This keeps children and guests on the right side, it is no protection against somebody who controls a device. Setting the first limit asks the admin for a PIN if there is none, because without one everybody can come in as the admin.

- `type` is `xtream`, `m3u`, `jellyfin`, `emby`, `folder` or `link`; `url` is the address of a playlist, `guide` of a guide of its own. `jellyfin` and `emby` have the token of the login as `pass`, and also `{server, userId, who}`: the numbers of the server and the user there, and the person who signed in. `link` has `{links: [{name, url, live}]}`, and its `sid` is that of the word `link`. `folder` is the films of Home itself; a folder or a file on one device stays there and has no record. Home writes this one itself as soon as its library has a folder: `{"addresses":[],"guide":"","name":"<name of Home>","on":true,"pass":"","type":"folder","url":"","user":""}`. It does so once (the file `own-films` in its data folder says so) and never over a record that is there, so films that somebody removed or switched off stay that way. A device that gets it makes the service from it, with the address of Home and its own token. `on` counts when a device gets the service for the first time; later each device decides for itself.
- `icon` of a title of Home's own library is `home:/Items/<id>/Images/Primary?tag=...`: whoever shows it puts `http://<address of Home as this device knows it>/media` in the place of `home:`. An address with a host in it means nothing on another device or away from home. Records from before have `http://<host>/media/Items/...`; for a title with the `sid` of Home it is read the same way. All other services have a whole address there.
- An `xid` can have `:` and `|` in it: a title is split at its first two `:`, and only a show has `|<season>x<number>`, after the last `|`.
- Settings so far: `language` (of titles, `Any` or its English name), `subtitles` (`Small`, `Medium`, `Large`), `chorder` (`name`, `number`).
- "Remove from Continue" and "Clear history" send removals. When several records count for one title (other versions), the latest counts, and removing it removes all of them.
- Removing a service sends the removal of the service only; what was watched on it stays at home, in case it comes back.
- A device that does not have the title (another service, or left out) keeps the record and shows nothing. If it has the film only as another version, the record counts for the whole title: look the version up in its group; failing that, the same tidy name and year.
- Which kinds of records take part is chosen on each device: progress and history, my list, services, settings (off at first). Reading and writing both stop for a kind that is off.

`apps/home/tests/vectors.json` has examples of all this to test against.

## Films on the server
Started with a folder, Home also gives its films: `GET /v1/films` lists them, `GET /v1/film/<id>` streams one (ranges, bearer token or `?token=`), `GET /v1/film/<id>/subs/<n>` gives a subtitle file beside it.
`{"films":[{"id":"<16 hex>","name":"<file name without its end>","folder":"<folders above it, or empty>","ext":"mkv","size":<bytes>,"added":<ms>,"subs":[{"n":0,"name":"en","ext":"srt"}]}]}`

## Safety
Tokens are kept hashed. Plain HTTP is for the home network only: the program refuses callers that are not from a private, link-local, loopback or Tailscale (100.64/10) address, and the web app shows nothing before somebody has signed in. Data lies in one folder with mode 700.
