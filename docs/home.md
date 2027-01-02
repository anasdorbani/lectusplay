# LectusPlay Home: how devices stay together

A small program on a computer that is always on at home (a server, a NAS, a Raspberry Pi). Every LectusPlay on the home network keeps its progress, lists, services and settings there. Nothing leaves the house, there is no account. A device works without it and catches up when it is back.

## Finding it
HTTP on port **18333**. A device asks `GET /v1/hello` at every address of its own /24 (unicast, at most 64 at a time, 500 ms each), or at an address somebody typed (also a Tailscale one).
`{"app":"lectusplay-home","v":1,"id":"<16 hex>","name":"LectusPlay Home","new":true,"now":<ms>}`; `new` while nobody is there: no device has joined and there is no login. `now` is its clock.

## Joining
`POST /v1/join {"code":"482913","device":{"id":"<16 hex, made once>","name":"MacBook","kind":"tv|computer|phone|tablet|browser"}}` gives `{"token":"<64 hex>"}`.
- The very first device needs no code, as long as there is no login either. Every later one needs a code: a device that may let others in ([Whose device it is](#whose-device-it-is)) asks `POST /v1/code`, gets `{"code":"482913"}` and shows the six digits, good for 5 minutes and one use. Five wrong codes at home end the code. From outside they end it for nobody at home: after five from one address the digits no longer work for that address, after fifty in all for nobody outside, and only the key of the QR code does. A wrong or old code: 403 `{"why":"code"}`.
- **Without typing, a new phone or tablet:** a joined device shows a QR code next to the digits. `POST /v1/code` also gives `"key":"<32 hex>"`, which joins like the code does (`{"key":...}` in `/v1/join`), one use, same 5 minutes; whichever of the two is used ends both. It gives `"at":"192.168.1.20:18333"` as well (and so does `/v1/ask`): where a phone finds Home, never localhost. The QR holds `http://<at>/j#<key>`. The phone's own camera opens that page, which opens the app at once through `lectusplay://join?at=<home>:18333&key=<key>` (and has a button for it, and one line for a phone without the app). The part after `#` never reaches Home or a log. The app joins and is done, no question.
- **Without typing, a new TV or computer:** it cannot scan, so it shows the QR code itself. `POST /v1/ask {"device":{...}}` (no token) gives `{"ask":"<16 hex>","secret":"<32 hex>","match":"47"}`, good for 5 minutes; 409 `{"why":"new"}` while Home is `new` (then it simply joins), 429 when there are too many. The QR holds `http://<at>/a#<ask>`, which opens the app of a phone that has joined: `lectusplay://allow?at=...&ask=...`. The app gets the device's name and its two digits from `GET /v1/ask/<ask>` with its token (404 when it is over), and shows them, "Let it in" or "No": `POST /v1/ask/<ask> {"ok":true}` with its token. The new device waits with `GET /v1/ask/<ask>?secret=<secret>` (answers at once or after at most 25 s): `{"state":"wait|yes|no|old","token":"..."}`; the token is given once.
- The same question also appears by itself on every device that may let others in and whose app is open: `GET /v1/wait` answers `"asks":[{"ask","name","kind","match"}]` as soon as there is one. A device adds the ones it knows, `&known=<ask>,<ask>`: Home answers at once when the open asks are not exactly those, so the question also goes away when somebody else answered it. So whoever has LectusPlay open on such a device just presses "Let it in". All others get `"asks":[]`. A device that said no is not asked again for that `ask`; at most 3 asks wait at a time, 10 an hour from one address.
- Who has joined is news for the others: `GET /v1/wait?...&came=` (empty: from now on; later `&came=<last>` of the answer before) also gives `"came":[{"id","kind","name"}],"last":<n>`, and answers at once when there is somebody. Only a device that was not there before counts, never the one that asks, and nobody older than two minutes. Without `came` in the question the answer has neither, so older apps see nothing new; an older Home ignores it, and then nobody is told.
- The digits stay as the way for everything else, behind "Type a code".
- All other calls carry `Authorization: Bearer <token>`. An unknown token: 401, the device is no longer joined and says so.
- `GET /v1/devices` gives `[{id,name,kind,seen}]` (`seen` ms), `DELETE /v1/devices/<id>` lets one go; every device may let itself go. What it plays, converts and takes along ends with it.

### Whose device it is
Home decides for every call what a device may, the same for an app and for the line of a browser (`rights.rs`):
- A device that joined with a code, or was let in, belongs to **the whole home**. It may do everything, and the app on it looks after people, PINs and limits. A TV that everybody uses joins this way.
- A device that somebody signed in on with a name and a password belongs to **that person**. An admin's may do everything, too. Anybody else's may do what is about that person: not let devices in or out or see them, not change people, limits or services, not look into what Home does (403 `{"why":"own"}`). `tests/rights.txt` has every call and who may ask it.
- What such a device gets of the records, and may change, is under [Records](#who-gets-which-records).
- When a person is removed, their devices are let go at that moment, browsers and apps made for Jellyfin as well: 401. What plays for them ends, they are out of every room, and the links for guests and the keys they made are over. A key is also over when who made it is an admin no more.
- In a home where nobody has a password every device is of the whole home.

## Signing in with a name and a password
A login belongs to one person. The password never leaves the device, not even inside the house.
- `salted = PBKDF2-HMAC-SHA256(password, salt, rounds)`, `key = HMAC-SHA256(salted, "Client Key")`, `stored = SHA-256(key)`. Home keeps `{name, salt, rounds, stored}` for a person: from these nobody can sign in. 100,000 rounds, 16 bytes of salt, everything in hex. The password is taken as UTF-8 in NFC, at least 6 characters; names are compared without case and without spaces around them.
- `POST /v1/login {"name":"Sam"}` gives `{"nonce":"<32 hex>","salt":"<32 hex>","rounds":100000}`, good for 60 s and one use. A name nobody has gets a made-up salt, always the same one, so an answer never tells who lives here.
- `POST /v1/login/<nonce> {"proof":"<64 hex>","device":{"id","name","kind"}}` with `proof = key XOR HMAC-SHA256(stored, nonce + device.id)` (the two as text one after the other, `stored` as its 32 bytes) gives `{"token":"...","who":"<id of the person>"}`. Wrong: 403 `{"why":"login"}`. After 5 wrong ones for a name, or 20 from one address, within 5 minutes: 429 `{"wait":<seconds>}`, for both calls and also for names nobody has. A right one ends the count of its name. Every nonce is over after one try, right or wrong.
- The device has joined then, opens as that person without their PIN, and belongs to them ([Whose device it is](#whose-device-it-is)).
- `PUT /v1/logins/<who> {"name","salt","rounds","stored"}` makes or changes a login (409 `{"why":"name"}` when somebody else has the name), `DELETE /v1/logins/<who>` takes it away, `GET /v1/logins` gives `[{"who","name"}]`, on the device of somebody who is not an admin only their own. A device that signed in as somebody who is not an admin may only change that person's own; one that joined with a code may change all, after the app asked for the admin's PIN. Otherwise 403 `{"why":"own"}`. Who the admin is comes from the records `person|<who>`. When a person is removed (`v: null`), their login and their devices go too.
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
| `/tv/` | the app for the TVs of LG and Samsung ([screens.md](screens.md)), whose browsers `/` leads there. It uses `/v1` with a token of its own, as a device, and `/media` |

A new Home begins with "Create your account"; that person is the admin. Everybody else signs in with their own name and password, or is let in by a device that is in.

**Who may do what.** Home decides it for every call; that the page also hides it is only for looks.
- A browser is known by a cookie that no page can read (`HttpOnly`, `SameSite=Strict`). It is a device of kind `browser` in "Your devices". The admin removes it there, and it is signed out at once.
- The admin changes people, services and devices. Anybody else gets their own records and those they need to see, only the services they may see, with their age limit already applied, and changes only what is their own.
- The login of a TV service never reaches a browser, not even the admin's. The page sees that there is one, and may write a new one.
- A browser never names an address. It asks for a title and gets a ticket, which works for that browser only and ends 12 hours after its last use. Home fetches only what its own lists and their playlists lead to. Into the home network that is nothing but the services themselves; on the computer of Home, only at their very port.
- A call with an `Origin` is refused unless that is the address it was asked at, and that address is one only a home network has (an address of the network, a name without a dot, `.local`, `.lan`, `.home`, `.internal`, `.home.arpa`, `.ts.net`), or the one the admin allowed ([Away from home](#away-from-home)).

**What plays.** The browser plays films itself, HLS with hls.js, and channels (MPEG-TS) with mpegts.js; both come with the app. Browsers do not know every sound: AC-3, E-AC-3, DTS, TrueHD and MP2 are common on TV services. Home reads what is in a film or channel before it plays. When the browser does not know the sound, Home lets ffmpeg make AAC of it and leaves the picture of a service as it is: one ffmpeg for each film that plays, four for one browser and twelve in all, and it ends when the viewer leaves. The Docker image has a full ffmpeg in it, with the drivers for the graphics chips of Intel and AMD. Elsewhere Home takes the one that is installed (`HOME_FFMPEG`, beside the program, or `PATH`), and for its own library also one that the admin let it fetch, in `tools` in its data folder. Without one the picture plays, and the page says that this browser can't play the sound but the apps can. What the browser cannot show from a service (HEVC in many, MPEG-2 in all) plays in the apps. Films of its own library Home converts whole, picture and sound, for every device that needs it ([library.md](library.md)).

**Memory.** The lists are loaded when the first browser comes and let go five minutes after the last one left. `tests/web_app_test.py` and `tests/web_play_test.py` try all of it in Chromium.

## Away from home
Home makes no account anywhere, opens no port and asks no router for one. A device finds it from outside through Tailscale, or by an address of one's own behind a reverse proxy.

**Addresses.** One Home has several, and a device keeps them all. An address is written in one way only: `<host>:<port>` for the plain HTTP of the home (`192.168.1.20:18333`, the port always there, an IPv6 address in brackets), and `https://<name>[:<port>][/<path>]` for one of one's own (no `:443`, no `/` at the end); the host in small letters. `places` in the vectors has examples.
- `GET /v1/hello` with a token also gives `"addresses":[{"at":"192.168.1.20:18333","kind":"home"},{"at":"100.101.102.103:18333","kind":"tailscale"},{"at":"https://films.example.org/lectusplay","kind":"own"}],"at":"<mark>"`, the best first: each network of the home, Tailscale by number and by name, the one of one's own. Without a good token they are never told. A `kind` nobody knows is an address like the others.
- `GET /v1/wait?...&at=<mark>` brings the same two as soon as the list is not the one with this mark (empty: none yet). Without `at` they never come, so an older app sees nothing new. `&tailscale=on|off|none` says whether this device has Tailscale, for the page of the admin.
- A device keeps what it is told in place of the list before. Those it joined by or that somebody typed stay beside it (four at most).

**Which one is used.** The one that was good last is asked first, 250 ms later the next one in the order of Home as well, and so on, at once when nobody is left to wait for; the first that proves to be this Home is used. Nobody waits for a dead one. In another network than before, the first of the list is asked together with the last good one, and when a later one was faster the better ones get 300 ms more. `127.0.0.1` comes before all others. The one that was found counts for 60 s after its last answer, and only as long as the device is in the same network: its own addresses towards `192.0.2.1`, `192.168.1.1` and `100.100.100.100` are still the same (the system tells them, nothing is sent). When a call gets no answer, a `GET` and `/v1/sync` are asked once more by whatever is found then.

**It is the same Home.** `192.168.1.20` is somebody else in a hotel. So before anything with the token is sent to an address, it has to prove that it is Home, and it never gets more than this question. What both know is the token on one side and its SHA-256 on the other, since joining; nothing new has to be given out.
- `key = HMAC-SHA256(SHA-256(token), "lectusplay proof")`; the token as its 64 letters, both results as 32 bytes.
- `POST /v1/prove {"nonce":"<32 hex, new each time>","at":"<the address that is asked, as above>","who":"<64 hex>"}` with `who = HMAC-SHA256(key, "device\n" + nonce + "\n" + at)`. No token, no number of the device: a stranger learns nothing.
- Home looks for the device whose `who` this is and gives `{"proof":"<64 hex>","name","now"}` with `proof = HMAC-SHA256(key, "home\n" + nonce + "\n" + at + "\n" + <number of Home>)`. The device works out the same and compares all of it. Anything else is not its Home. `proofs` in the vectors has examples.
- Home answers only when it was really asked at `at`: the `Host` is the same, and an address of the home was not asked for from outside. Otherwise a stranger in a hotel could fetch the answer from the real one. In all other cases 403 `{"why":"who"}`.
- A device that was let go gets its proof for 400 days more, so that it hears the 401 for its token from Home itself.
- **From before.** `hello` has `"proof":1` when Home can do this. A device that joined with 0.3.0 needs nothing new, as its token is all it takes: it asks for the proof as soon as `hello` has this. Once a Home has proven itself, the device remembers that and never again accepts one that cannot, whatever its `hello` says. A Home that cannot yet (0.3.0) is known by its number `id` as before, but only at addresses the device came in by itself. An older app with a new Home works as it did.

**Behind a reverse proxy.** Off at first; `apps/home/proxy` has files for Caddy, nginx and Traefik.
- Where a call comes from is decided by the name it asks for, not by the address it is from: a router or a container gives strangers addresses of the home. The `Host` is one that only a home network has (as for `Origin` above): it comes from the home. It is the address of one's own, with its port or without any: from outside, whoever asks. Another name: whoever asks is treated as from outside, and with any sign of a proxy (`X-Forwarded-*`, `Forwarded`, `X-Real-IP`, `Via`) nobody is answered, 403 `{"why":"address"}`.
- `X-Forwarded-For`, `-Proto` and `-Host` count only from this very computer and from the proxies the admin named. The one who asks is the last in `X-Forwarded-For` that is no such proxy. `-Host` counts only when the `Host` itself is one of the home. At the address of one's own any other proxy gets 403 `{"why":"proxy"}`, and a call that came without a lock 403 `{"why":"https"}`. By a home's name a proxy that is not named may do what somebody outside may; one that is, asks for a device at home when the one who asks is at home (`tailscale serve`), and otherwise gets 403 `address` (`tailscale funnel`).
- From outside `hello` always has `"new":false`; `/v1/setup` (403 `own`), `/v1/ask` (403 `away`) and joining a new Home without a code (403 `code`) are refused. Signing in, joining with a code or its key, and everything with a token work.
- Wrong passwords are counted for the one who really asks, IPv6 by its /64, and for a name by itself outside and at home: nobody outside can lock somebody out at home.
- The path of the address may stand in front of every path or be taken away by the proxy. An `Origin` has to be exactly the address. Over HTTPS the cookie is called `lectusplay-s`, has `Secure`, and goes only to the path.

**For the admin** (others get 403 `own`): `GET /v1/away?tailscale=on|off|none`, with what this device says of itself:
`{"state","next","tailscale":{"stands":"none|off|login|on","name"},"addresses":[...],"own":{"address","on","proxies":[...],"refused":{"from","why","at"}},"devices":[{"id","name","kind","way":"used|ready|home","used":<ms>}]}`
- `state`: `nothing`, `here` (Tailscale only on this device), `home` (only on the computer of Home), `ready` (on both), `own` (the address of one's own is on). `next` is the one step to show: `get`, `sign_in` or `switch_on` on the computer of Home, `get_here` or `switch_on_here` on this device, or `""`.
- `refused` is the last proxy that was sent away in the last day, and why: its address is the one to allow.
- `PUT /v1/away {"own":{"address":"https://films.example.org","on":true,"proxies":["172.18.0.0/16"]}}` sets all of it and answers like `GET`. 400 `address` when it is no name with HTTPS, 400 `proxy` when one is not of the home network.
- Home finds Tailscale at its network, at its socket (`/var/run/tailscale/tailscaled.sock`; a container needs it given) or with its program; `HOME_TAILSCALE` says where else.

## Installing it, and the apps from it
- One program without anything around it, for Linux, Windows and macOS: `lectusplay-home` runs it, `lectusplay-home install` lets it start with the computer (a systemd user unit, a LaunchAgent, or the Run key of the Windows user), `remove` ends that, `status` tells. Or Docker. The app on a computer has it built in too: Settings, Your devices, "Use this computer as the home"; it then runs while the app is open, on the same port, and this device joins it at `127.0.0.1`. When another program has the port, it says so and stays off. Data: `~/.local/share/lectusplay-home`, `~/Library/Application Support/LectusPlay Home`, `%LOCALAPPDATA%\LectusPlay Home`, `/data` in Docker; the one inside the app is in the app's own data.
- `GET /get` is the page "Get LectusPlay" for any browser: one button for the device that looks at it, the other apps below, and the three steps for a TV. On a Home without the web app `/` is this page too. A TV's browser gets one big button at `/`. The files come from the folder `apps` in the data folder when they are there (`GET /get/<file>`), otherwise from the newest release on GitHub (302). Only the names below are ever served. A small text file `version` beside them, such as `1.0`, is shown with the size. "I have it already" on a phone is `lectusplay://join?at=<home>` without a key, which only opens the app.
- Names never change: `LectusPlay-TV.apk`, `LectusPlay-Android.apk`, `LectusPlay-Wear.apk` (only on GitHub), `LectusPlay-Mac.dmg`, `LectusPlay-Windows.exe`, `LectusPlay-Linux.AppImage`, `LectusPlay-iPhone-unsigned.ipa`, `lectusplay-home-linux-x64`, `-linux-arm64`, `-macos`, `-windows.exe`.

## Keeping together
`POST /v1/sync {"since":<rev>,"set":[{"k":"...","t":<ms>,"v":{...}|null}]}` gives `{"rev":N,"now":<ms>,"set":[...]}` with every record newer than `since` that this call did not bring itself. `v: null` is a removal.
- One record, one winner: the later `t`; if equal, the greater JSON text of `v` (null is smallest). Server and devices use the same rule, so order does not matter. That text has its names sorted, no spaces, and only `"`, `\` and control characters escaped; it is compared as UTF-8. Numbers are whole.
- `t` is the device's clock put right by `now` of the last answer (`hello` has it too), and always later than the `t` of the record it replaces. The server lowers a `t` that is more than 60 s ahead to its own time, and then gives that record back; a device takes a record that comes back from the call that brought it as it is.
- With a library, `hello` has `"library":true` ([library.md](library.md)). `GET /v1/wait?...&library=<rev>` then also gives `"library":<rev>`, the number of the shelf as it is now, and answers at once when it is not the one in the question; `&library=0` asks for the first one. Every other number means that films came, went or are known better, so the lists are read again. Without `library` in the question the answer has none. A browser gets `["library",<rev>]` on its line.
- `GET /v1/wait?...&recordings=<n>` also gives `"recordings":<n>`, another number whenever something about recordings changed, then `/v1/recordings` is read again; and `"needs":[{"id","sid","title","words"}]`, what is recorded in a minute on a service whose screens are all taken. An app that plays something of the service `sid` shows `words` and lets the person choose: stop, or `POST /v1/recordings/skip/<id>`. `title` is empty when the programme is not for this person. `&recordings=0` asks for the first number; `?who=` says who watches. A browser gets `["recordings",<n>,<needs>]` on its line.
- `GET /v1/wait?since=<rev>` answers `{"rev":N}` as soon as something is newer, at the latest after 25 s. A device keeps one open while its app is in front, and syncs when it answers. After a change it syncs within 2 s; while a film plays, every 10 s and when it stops.
- Up to 2,000 records or 2 MB a call, both ways; `more: true` in the answer means ask again from its `rev`. A `since` that Home never reached (its data was put back from a copy) counts as 0; a device that sees a `rev` below its own sends everything again.
- The first join merges: both sides keep everything, the rule above decides where both have the same record. What has no time of its own on the device (a service, a heart) gives way to what Home has, and counts as new where Home has nothing or a removal.

## Records
`sid` names a service on every device: the first 16 hex of SHA-256 of `xtream\n<user>\n<password>` (a Stalker portal, whose user is a MAC address: `portal\n<MAC>\n<host of its first address>`), `m3u\n<address>`, `jellyfin\n<server id>\n<user id>` (Emby too), `folder\n<home id>` or `link`. It is worked out once and kept with the service, so a changed password does not change it.
A title is `<sid>:<kind>:<xid>`, kind 0 channel, 1 film, 2 show, exactly as `service:kind:xid` on the device with the number of the service replaced. `who` is the person: `0` at first, everybody after that a random whole number (1 to 2,147,483,647) made once, so that two devices never give the same one to different people. A device takes people first, then services, then the rest.

| Key | Value |
| --- | --- |
| `service|<sid>` | `{type, name, addresses[], user, pass, url, guide, on}` |
| `person|<who>` | `{name, face, color, kids, admin}`; exactly one person is `admin` (nobody marked: `0`; two marked after a merge: the smaller `who`), and the last admin cannot be removed, only hand it over; further admins have `rule\|<who>`; `face` and `color` are names from `design/brand/faces.json` (an unknown or missing one: the entry at the person's id modulo the length); a device that gets a record without `face`, `color` or `admin` keeps what it has and says it again; `v: null` removes the person and what is theirs |
| `limit|<who>` | what the admin set for a person, see Admin; none for the admin |
| `rule|<who>` | `{admin: true}`: an admin beside the marked one, see Admin. Only Home writes it; what a device sends is not taken, and it hears what is right |
| `pin|<who>` | `{salt, hash}`, hex: PBKDF2-HMAC-SHA256 of the PIN, 100,000 rounds, 16 bytes of salt, 32 bytes long; `v: null` is no PIN |
| `used|<who>|<date>|<device>` | `{min}`: minutes watched on that day (`2027-01-16`, local) on that device, for the daily limit; the sum of all devices counts. Dropped after 7 days |
| `more|<who>|<date>` | `{min}`: extra minutes the admin gave that day; they lengthen the daily minutes and also move `until` of that day |
| `seen|<who>|<title>` | film: `{name, year, icon, pos, len, done, ver}`; seconds, `ver` is the title of the version played |
| `seen|<who>|<title>|<season>x<number>` | episode: the same, with `name`, `year` and `icon` of the show, and `{show, ep, sub}`: the title of the show, the service's own number of the episode, its name without "S1 E2" |
| `list|<who>|<title>` | My list and favourite channels: `{name, year, icon}` |
| `love|<who>|<title>` | a song, an album or an artist somebody likes: `{kind, name, by, icon}`; `kind` is `song`, `album`, `artist`, `photo`, `book` or `audiobook`, `by` who sings it |
| `heard|<who>|<title>` | how often somebody heard a song: `{n}`; its time is the last time. Only Home writes it, and devices that are not of an admin do not get it: they ask for songs instead ([library](library.md)) |
| `hear|<who>|<title>` | where somebody is in an audiobook or an episode of a podcast: `{name, year, icon, pos, len, done}`, seconds in the whole of it; Home writes it (`POST /media/UserItems/<id>/UserData`) |
| `read|<who>|<title>` | where somebody is in a book: `{name, icon, part, at, share, done}`: the part or page, the letter in it, and the share of the whole in thousandths ([library.md](library.md), "Reading") |
| `play|<who>|<id>` | a playlist: `{name, items, t}`, `<id>` is 16 hex; `items` are titles in their order, an episode as `<title>\|<season>x<number>`; `t` is when it was made |
| `bell|<who>|<tmdb id>` | a film that is not in any list yet and the person wants to be told about: `{name, date}`, the date as `2027-01-16`; `v: null` when the bell is off or the film was seen to have come. Belongs to "my list" |
| `last|<who>` | the last channel: `{title, name}` |
| `set|<name>` | a setting that means the same everywhere: `{v}`, a text |
| `share|<sid>` | everybody watches the channels of this service by Home: `{on: true}`, see [Live TV](#one-screen-for-everybody) |
| `chan|<sid>|<entry>`, `chan|<sid>`, `hide|<who>|...`, `group|<who>|<id>`, `order|<who>` | what the home and a person made of the channels, see [Live TV](#live-tv) |
| `episodes|<who>|<title>` | the newest episode of this show first: `{first: "new", name, year}`; none, or any other `first`, is the oldest first. With another number the show is found by its tidy name and year |

### Who gets which records
A device of the whole home and an admin's app get all records and may change them. Home takes `rule|` from nobody.
An app on the device of anybody else gets and changes this:

| Records | It gets | It may change |
| --- | --- | --- |
| `seen`, `list`, `love`, `read`, `play`, `last`, `bell`, `hide`, `group`, `order`, `episodes` | the person's own | the person's own |
| `used` | the person's own | what this very device counted, and never to less |
| `heard` | nothing | nothing |
| `person` | all | the own `name`, `face`, `color`; `admin` and `kids` stay as they are |
| `limit`, `rule` | all, so that the app knows who the admin is and who has limits | none |
| `more` | the person's own | none |
| `pin` | the own; of others only that there is one | the own |
| `service`, `chan` | of the services the person may use, with the login, since the app fetches the lists itself | none |
| `set` | all | all |

- What it may not change is no error. Home leaves it out, and the answer has the record as it really is, `v: null` when there is none. About the lists of others and about services it does not have for this person Home says nothing; what such a device has of them stays there.
- For the PIN of somebody else it gets `{"hash":"000…","salt":"000…"}`, a millisecond older than the real one. No digits lead to it. The app asks for the PIN when somebody wants to change to that person there, and never finds it right: without the record it would take them for a person without a PIN. So an admin changes limits on a device of their own or of the whole home. Home never keeps such a record.
- When somebody may use more services or becomes an admin, Home gives the records that were not for them until then a new `rev`, so they come with the next call.
- A browser gets less still: only the own `person` and `limit`, no `pin` and no `rule`, and never the login of a service.

### Admin
The first person is the admin, and may make others admins, too. They may do everything the first one may, and no limits count for them. Home keeps who it is:
- `GET /v1/admins` gives their numbers, the marked one first. `PUT /v1/admins/<who> {"admin": true|false}` makes somebody one or takes it away, for a device that may do everything, otherwise 403 `{"why":"own"}`. The last one stays: 409 `{"why":"last"}`. In the browser app these are the calls `home_admins` and `home_set_admin` of the line.
- One person stays marked with `admin` in `person|<who>`, all others have a record `rule|<who>`. Apps up to 0.3.0 know only one admin, and would take the mark from a second one with their next change of a person. They do not know `rule` and leave it alone; for them the marked person is the admin and all others are not.
- When the marked one gives it up or is removed, another admin gets the mark. A removal of the only admin is not taken, unless somebody marked comes in the same call, or the first person (`0`) never had a record: they are the admin again then (where people sign in, only if `0` has a login).
- There may be any number of people. Apps up to 0.3.0 add no more than six themselves, and show all that come.

Only an admin adds, changes, switches or removes services, adds and removes people, lets devices in, and sets limits. `limit|<who>` is
`{services, groups, age, unrated, minutes, until, record, settings}`; a missing field means no limit:
- `services`: list of `sid`; missing = all, also ones added later.
- `groups`: `{"<sid>:<kind>": {"mode": "only"|"not", "ids": ["<category id>", ...]}}`. `not` hides these and shows new ones, `only` shows these and hides new ones ("New groups: hidden until you allow them").
- `age`: highest age (0, 7, 12, 16, 18). A title with a known higher age is hidden. `unrated: false` hides titles whose age is not known (they are shown otherwise; the page says how many are unknown). Categories marked adult are always hidden with an `age` under 18.
- `minutes` a day and `until` (`"20:30"`, watching ends then and starts again at 06:00).
- `record`, `settings`: `false` takes recording, or everything in Settings but the person's own look, subtitles and picture.
- A person with `kids: true` starts with `{"age": 12, "record": false, "settings": false}`.
The device keeps to the limits, in every list, search, suggestion, Home row, history, player (next channel, versions, episodes) and phone remote. For its own library, recordings, rooms and in a browser Home keeps to them itself; of TV services it only passes them on to an app. This keeps children and guests on the right side, it is no protection against somebody who controls a device. Setting the first limit asks the admin for a PIN if there is none, because without one everybody can come in as the admin.

- `type` is `xtream`, `m3u`, `jellyfin`, `emby`, `folder` or `link`; `url` is the address of a playlist, `guide` of a guide of its own. `jellyfin` and `emby` have the token of the login as `pass`, and also `{server, userId, who}`: the numbers of the server and the user there, and the person who signed in. `link` has `{links: [{name, url, live}]}`, and its `sid` is that of the word `link`. `folder` is the films of Home itself; a folder or a file on one device stays there and has no record. Home writes this one itself as soon as its library has a folder: `{"addresses":[],"guide":"","name":"<name of Home>","on":true,"pass":"","type":"folder","url":"","user":""}`. It does so once (the file `own-films` in its data folder says so) and never over a record that is there, so films that somebody removed or switched off stay that way. A device that gets it makes the service from it, with the address of Home and its own token. `on` counts when a device gets the service for the first time; later each device decides for itself.
- `icon` of a title of Home's own library is `home:/Items/<id>/Images/Primary?tag=...`: whoever shows it puts `http://<address of Home as this device knows it>/media` in the place of `home:`. An address with a host in it means nothing on another device or away from home. Records from before have `http://<host>/media/Items/...`; for a title with the `sid` of Home it is read the same way. All other services have a whole address there.
- An `xid` can have `:` and `|` in it: a title is split at its first two `:`, and only a show has `|<season>x<number>`, after the last `|`.
- Settings so far: `language` (of titles, `Any` or its English name), `subtitles` (`Small`, `Medium`, `Large`), `chorder` (`name`, `number`).
- "Remove from Continue" and "Clear history" send removals. When several records count for one title (other versions), the latest counts, and removing it removes all of them.
- Removing a service sends the removal of the service only; what was watched on it stays at home, in case it comes back.
- A device that does not have the title (another service, or left out) keeps the record and shows nothing. If it has the film only as another version, the record counts for the whole title: look the version up in its group; failing that, the same tidy name and year.
- Which kinds of records take part is chosen on each device: progress and history, my list, services, settings (off at first). Reading and writing both stop for a kind that is off.

`apps/home/tests/vectors.json` has examples of all this to test against.

## Live TV
What counts for the whole home is only changed by the admin: another name for a channel, which guide belongs to it, and how far that guide is moved. What a person hides, groups and orders is only theirs. `apps/core/src/channels.rs` does all of this in one function, `apps/core/tests/channels.py` does it a second time from this text alone, and `apps/core/tests/channels.json` has examples with what must come out, for every language.

**An entry** is a channel in 16 letters, so that a record can hold thousands. A service may give a channel another number at any time, so an entry has its number, and also its name and guide. The parts of a channel are `id` (its `xid`), `name` and `quality` (0 to 4) as the list of the app has them, and `guide`, its name in the guide in small letters, or empty.
- `hash(bytes)` is FNV-1a with 64 bits (begin `cbf29ce484222325`, factor `100000001b3`, all hex), then `h ^= h>>33; h *= ff51afd7ed558ccd; h ^= h>>33; h *= c4ceb9fe1a85ec53; h ^= h>>33`, everything without a sign and cut to 64 bits. `letters(h, n)` are the lowest `6*n` bits of it as `n` letters of `A-Z a-z 0-9 - _` (A is 0), the highest six bits first.
- `tidy(name)` is without all characters up to U+0020, and with A to Z made small; nothing else changes. `called` is `tidy(name)`, a line feed (U+000A), and `quality` as a digit. All texts are hashed as UTF-8.
- The entry is `letters(hash(id), 5)`, `letters(hash(called), 2)`, `letters(hash(guide), 2)`, `letters(hash(called + "\n" + guide), 7)`, one behind the other. The last seven may be dots instead: then only the number counts.

**Finding the channels of a list of entries**, all in one go. An entry and its service that come more than once in the list are one, and lead to the same channel.
1. Each entry, in the order of the list: the first channel of that service with the same letters 1 to 5 (number) and the same last seven (name and guide).
2. Each entry that found nothing yet, in the same order: the first channel of the service with the same last seven that no entry has.
3. Each entry that found nothing yet, in the same order: the first channel with the same letters 1 to 5, and the same 6 and 7 (name) or the same 8 and 9 (guide).

A channel is given once: when step 1 or 3 finds one that another entry has, the entry leads nowhere, and is not looked for again.

An entry that leads nowhere stays in its record and does nothing: the channel may come back, or the service is off on this device.

| Key | Value |
| --- | --- |
| `chan|<sid>|<entry>` | `{name, guide, shift}`, each may be missing: as the service says. `guide` is a channel of the guide, in small letters; empty is "No guide". `shift` is in minutes, more is later, at most 1440 either way (anything else counts as missing) |
| `chan|<sid>` | `{shift}`: the guide of the whole service. A channel with its own `shift`, also 0, has only that one |
| `hide|<who>|<sid>|<letter>` | `{hide, show}`: entries one behind the other, sorted. The record is that of the first letter of the entry, so there are 64 for each service, and hiding one channel writes a small one. `show` has those that are shown though their category is hidden |
| `hide|<who>|<sid>|groups` | `{groups: [["<category id>", "<name>"], ...]}`: hidden categories, with all that comes into them later |
| `group|<who>|<id>` | `{name, at, of, items}`: a group of one's own, `<id>` is 16 hex. Groups stand in the order of `at`, then of `<id>`. `of` is a list of `sid`; `items` has 17 letters for each channel: the place in `of` as one letter (A is 0), and the entry |
| `order|<who>` | `{of, runs}`: channels that were moved. Each run is a text like `items`: first the channel they stand behind, then the one they stand before, then the moved ones. 17 dots are none: the begin or the end of all channels |

**Putting it on a list.** What goes in: the channels of all services, each number of a service once, in the order the person chose for lists (`chorder`), with `limited` for those the admin does not let them see (or without those, if they are not known); and the categories this person may see. What comes out:
1. *The home.* For each service the entries of its `chan` records, in the order of their keys as bytes, are found; the one that leads to a channel gives its name, guide and shift. A `name` of nothing or only spaces counts as missing. A shift of 0 is none.
2. *Categories.* For each pair of `groups`: the category of that service with the same `tidy` name and the same id; else the first with that name; else the one with that id. It is hidden.
3. *Hidden channels.* All in hidden categories; without those that the `show` of the service lead to; and with those that its `hide` lead to. The entries of all 64 records are found together, `show` and `hide` each by itself, in the order of their keys.
4. *The order.* The entries of all runs are found together, in the order they are written. Then one run after the other: its channels are taken out of where they are and put, in their order, behind the first one. When that one leads nowhere: before the second one. When the first one is dots: at the very begin, unless the second one leads somewhere. When neither leads anywhere and the first is not dots, the run does nothing. An entry that leads nowhere is left out, and one that would go behind itself is passed over.
5. *What is shown* is every channel that is neither hidden nor `limited`, in this order. *Hidden* is what this person hid, without what is `limited`, in the same order, to bring it back.
6. *Own groups* have the channels their entries lead to, in the order of the group, and only what is shown: a hidden or limited channel never comes back through a group. A group in which nothing is shown stays, empty.

**Changing it.**
- Whoever renames a channel writes the record that counts for it now, whatever entry it has; its own entry is only for the first one. Other records that lead to the same channel by its number are removed.
- An entry gets dots when it is hidden while another channel with the same last seven letters is still shown: some services have a channel twice, and the other one must not go when the first is gone.
- Hiding a category takes its channels out of `show`. A channel that was hidden by itself stays hidden when the category comes back.
- A group keeps what is in it but not shown. The order is written anew with as few moved channels as possible, and keeps the runs of channels that are not there now.
- No value is longer than 60,000 bytes (about 3,400 channels in a group or moved by hand); an app says so when it is too many.
- These kinds belong to "my list" on a device that switches kinds off, `chan` to "services". A person who is removed takes `hide`, `group`, `order` and `episodes` with them: Home writes the removals itself, also of one that a device brings later. In the browser app everybody has and writes their own, and `chan` comes to those who may have the service and is only taken from an admin.
- Apps up to 0.3.0 know none of these kinds. Home, phones and computers keep them as they are and pass them on; TVs leave them out and have them again after an update that asks from the start (`since` 0).

**Choosing a guide.** The likeliest come first. A name is made small and without accents, `+` becomes the word `plus`, and words about the picture (`hd fhd uhd qhd sd hq lq 4k 8k hevc h264 h265 50fps`) are left out, unless nothing else is there; the rest is written together. Equal is 100. Otherwise it is 198 times the pairs of neighbouring letters they share, divided by all pairs of both; 30 less when their numbers are not the same. The best of the names and of the id without its last part (`.uk`, up to three letters) counts, and what is under 30 is left out.

### Channels ready made
For an app that cannot work out lists of thousands of channels itself, such as the one on the TVs of LG and Samsung. Home puts all of the above on them, and the limits of who asks (`?userId=` as in `/media`), and leaves out the channels for adults. With the token of a device; not for keys of other programs. An `id` here is `<sid>:0:<xid>`, times are in milliseconds.

| Call | What it does |
| --- | --- |
| `GET /v1/live` | `{"count","groups":[{"id","name","own","count"}],"last"}`: first `hearts`, the favourites, then own groups (`own:<id>`), then the categories. `last` is the channel seen last, or "". The first call ever waits until the lists are there; the guide comes later |
| `GET /v1/live/channels?group=&from=&most=` | `{"group","count","from","at","channels":[{"id","name","number","picture","group","heart","past","now","next"}]}`. Without `group` it is all of them; `most` is 1 to 100, else 60. `now` and `next` are `{"name","about","start","stop"}` or null. With `at=<id>` or `number=<n>` it answers the part with that channel and its place in `at`: looked for in the group first, then in all, and then `group` is "" |
| `GET /v1/live/guide?id=&back=<hours>` | `{"channel","programmes":[...]}`: from now, or so many hours before, to five days ahead |
| `POST /v1/live/heart {"id","on"}`, `POST /v1/live/last {"id"}` | writes the records `list|<who>|<id>` and `last|<who>` |
| `GET /v1/live/picture/<name>?ApiKey=<token>` | the picture of a channel. Its address stands in `picture` |

Errors: 401 `token`, 404 `group` or `channel`, 429 `many`. A channel plays with a ticket of the kind `own` ([Other screens](#other-screens)). Home begins its list with three pieces of two seconds, as browsers give up on less.

**The daily minutes and the evening** of such an app are counted by Home; every other app of LectusPlay counts by itself. `POST /v1/time?who=<person> {"plays":true}` says whether something is watched: when it begins, when it stops, and every ten seconds between, also with `false` while music plays. The answer is `{"left":<seconds>,"sound":<seconds>}`, null when nothing ends it: `left` for what is watched, `sound` for what is only heard, which the minutes do not end, only the evening. Home goes by its own clock and writes `used|<who>|<date>|<number of Home>` for each full minute of films and channels. From the first such call on, nothing begins on that device any more once the time is over: 403 `time` for `PlaybackInfo`, films and their tickets, and in the evening songs too, and the ticket that runs ends. The page says when five minutes are left, and then "That's it for today". `{"more":30}` gives so many minutes from now on (the record `more|`); the page asks for the admin's PIN before, and a device of somebody with limits gets 403 `own`.

### One screen for everybody
With the record `share|<sid>` (`{on: true}`, only an admin writes it) Home fetches a channel of this service once and gives it to everybody who watches it: the service sees one screen, however many watch, and a recording of the same channel takes the same connection. For services of the type `xtream` and `m3u`. Another channel needs another screen; when all are taken (`screens` in the [settings](#recordings), or what the service says) nobody new gets one. A recording that needs the last screen gets it, a minute after the question whether that is all right.

- `POST /v1/shared {"sid","channel"}` with the token of the device, `channel` being its `xid`, gives `{"at":"/shared/<32 hex>/play.ts"}`. A device of the whole home says who watches with `?userId=`. 404 `channel` when the service is not shared, does not have it, or this person may not have it: then the app asks the service itself.
- `GET` of this address is the channel as the service sends it, without an end, for whoever has the address. It begins with the last whole picture, so there is something to see at once. 429 `busy` when no screen is free, 403 `own` when the person may not have it any more, 502 `stream` or the number of the service when that sends nothing. It is asked every few seconds whether the person still may. An address is good for 12 hours after it was last used.
- Browsers, other screens and the app on LG and Samsung get all they play by Home and do this by themselves.

## Recordings
Home records from the services of the type `xtream` and `m3u`: one programme, a whole series, or a time on a channel. `apps/home/record` does it, `apps/home/src/media/taped.rs` tells it who may what. Everybody who is signed in asks for themselves, at `/v1/recordings`; a device of the whole home says who asks with `?userId=`, as in `/media`, and without it is the admin. In a browser the same goes over the line as `home_ask`, for whoever watches there, with addresses of pictures that only Home understands. Not for apps made for Jellyfin, and not in a Home inside the app of a phone or a TV (404). All bodies and answers are JSON, times are milliseconds since 1970.

| Call | What |
|---|---|
| `GET /v1/recordings` | `{recordings:[...], planned:[...], series:[...], space:{used, limit, free, spare}, needs:[...]}`: only what this person may see. `needs` as in `/v1/wait`. `mine` says whether they may change it |
| `POST /v1/recordings` `{kind, sid, channel, start, stop, title, sub?, about?}` | `kind`: `once` (one programme, followed when it moves), `series`, `time` (whatever is on; `week` for each week, see below). `channel` is its `xid`. Any field of a rule may be added. Gives `{id, planned:[...]}`: what comes of it, also when there are too many at once |
| `PUT /v1/recordings/rule/<id>` | `{only_new, any_channel, same_time, keep, days, before, after, week}`: any of them. `keep`: how many, 0 for all. `days`: how long, 0 for as long as there is room. `before`, `after`: minutes, null for what the settings say. `week`: 1 Monday, 2 Tuesday, 4 Wednesday, ... added up |
| `DELETE /v1/recordings/rule/<id>` | not recorded any more; what is there stays |
| `POST /v1/recordings/order` `{ids:[]}` | rules, the most important first |
| `POST /v1/recordings/skip/<planned id>` `{skip}` | leaves out one of a series, or takes it back |
| `POST /v1/recordings/take/<planned id>` `{sid, channel, start}` | this other time of it, one of `clash.again` |
| `POST /v1/recordings/stop/<id>` | ends one that runs; what is there stays |
| `PUT /v1/recordings/<id>` `{keep?, days?}` | never deleted to make room; or deleted in so many days, 0 for never |
| `DELETE /v1/recordings/<id>` | the file too. It is not recorded again |
| `GET`, `PUT /v1/recordings/settings` | only the admin: `{folder, limit, free, before, after, adverts, pack, screens:{<sid>:n}, zone}`; `limit` and `free` in GB |
| `POST /v1/recordings/tuners` `{address?}` | only the admin: looks for HDHomeRun boxes for two seconds: `{found:[{id, name, model, url, screens, channels}]}`. One becomes a service `{type:"m3u", name, url}`; how many screens it has is found out from the box |
| `POST /v1/recordings/look` | only the admin: fetches channels and guides now |

A recording: `{id, rule, state, mine, title, sub, about, season, number, sid, channel, name, picture, start, stop, from, to, seconds, bytes, missing, late, holes:[{at, seconds}], parts, words, keep, until, past, marks:[{kind:"advert", from, to, sure}], item}`; `state` is `now`, `packing`, `done` or `failed`; `item` is its number in the library, which plays it (`/media/Items/<item>`), and is missing until the library has it. 
Something planned: `{id, rule, mine, will, title, sub, ..., from, to, moved, past, gone, head, words, clash}`; `will` is `record`, `lost` or `skip`. When too many are wanted, `head` is "Three at once on Friday, 21:00", `words` the sentence below it, and `clash` `{at, wanted, most, others:[ids], again:[{sid, channel, name, start, stop}]}`.
No: 400 `bad`, 403 `record` (may not record), `own` (not theirs), 404 `path`, `channel`, 409 `over` (that programme is over and the service does not keep it), each as `{"why":...}`.

- **Limits.** `record: false` takes recording away (403 `record`), and a child without a `limit` record has none either. A channel is there for somebody by `services`, by the category `<sid>:0` in `groups`, and by `age`: nothing marked adult below 18, and no programme whose guide says a higher age; with `unrated: false` also none without an age, as with films. That is about programmes and recordings: a channel itself has no age, and stays in the list. What they may not have is in no list, and its recording is in no list of `/media` for them either.
- **In the library.** With the first recording the folder of recordings becomes a folder of the library, "Recordings", if it does not lie in one already. An admin who takes it out there keeps it out until recordings go to another place. Adverts that were found become marks of the file (`by: "found"`).
- **Not twice.** What the library has already is not recorded: a film with the same name and year, an episode with the same show and numbers. Recordings themselves do not count there, so a bad one is made again.
- **Screens.** The browsers that play something of a service through Home count as screens in use. Devices ask a service themselves, and Home does not know of them.
- To make room Home deletes the oldest recordings that were seen to the end by whoever wanted them, never one with `keep`.

## Looking after it
Everything below is for an admin (403 `{"why":"own"}` for anybody else), over HTTP with the token of a device and in the browser app through `home_ask`. A Home inside the app of a phone or a TV does not have it (404). What goes wrong comes as 400 `{"why","words"}`; the words can be shown as they are.

### A copy of everything
One file has all that cannot be made again: records, logins, devices, settings of the library and of ways in from outside, what was changed by hand, pictures somebody chose, subtitles somebody brought, the list of recordings. Films, recordings, and what Home fetches or makes again are not in it. Home makes one in the night to Sunday (at 3, or as soon as it runs again) and before the first start of another version. The newest five stay.

- `GET /v1/care/copies` gives `{"copies": [{"id","made","why","version","home","bytes"}], "weekly", "folder", "at", "there", "locked": false, "words", "last", "problem", "put_back": {"at","ok"}}`, the newest first. `why` is `week`, `update`, `back` (made before another one was put back), `hand` or `brought`; `version` is empty for data of 0.3.0. A copy that is damaged has `"broken": true`, one of a newer program `"newer": true`. `words` say that the copies in the folder are not locked; an app shows them beside the folder. `at` is the folder they are in, `there` whether it can be found, `problem` why the last one by itself was not made.
- `POST /v1/care/copies` makes one now. `DELETE /v1/care/copies/<id>` throws one away. Both give the list.
- `PUT /v1/care/copies {"weekly": true, "folder": "/mnt/other"}` changes either. An empty folder is `backup` in the data folder. In a container the folder has to be mounted.
- `POST /v1/care/copies/<id>/back` puts one back: `{"again": true}`. First the copy is read as a whole, then one of today is made, and only then anything changes. Home ends and starts anew within the same program; whoever asks meanwhile waits for a moment, and `put_back` tells how it went. When the power goes in the middle, it is all of the old or all of the new.
- `POST /v1/care/copies/<id>/file {"password"}` gives `{"at","name","bytes"}`: `GET <at>` is the file, locked with that password (8 characters at least), once and within half an hour, without a token. Without the password nobody can open it, not even Home.
- `POST /v1/care/bring {"bytes"}` gives `{"at"}`. `PUT <at>?from=<n>` with up to 2 MB each brings the file and answers `{"got"}`; 409 with `{"got"}` says where to go on. `POST <at> {"password"}` ends it and gives the copy as it is in the list now. A wrong password (`why`: `password`) can be tried again. A plain `home.jsonl` of an older Home can be brought, too.

A copy in the folder is not locked and has the logins of services in it, as the data folder does. Only the user Home runs as can read it (mode 600, and 700 for a folder that Home makes); a disk without such rights, as many USB sticks, does not keep others out. The file: `LectusPlay copy 1`, then with gzip one line of JSON about it, each file as `{"file","size"}` and its bytes, and at the end `{"end": "<SHA-256 of all before>"}`. A locked one: `LectusPlay locked copy 1`, 16 bytes of salt, memory (KiB), rounds and lanes of Argon2id as three numbers of 32 bits (little endian), then pieces of 64 KiB with ChaCha20-Poly1305 (nonce: 7 zeros, the number of the piece in 4 bytes, 1 for the last one; all before the pieces is authenticated with each).

What was watched, messages, keys and links for guests are in it, too.

**What wins when one is put back.** On the same home the records become those of the copy, newer than what any device has, so that devices take them and do not send the old ones again; what somebody changes afterwards counts as always. Nobody gets a way in back that was taken away since: devices, admins, PINs, passwords, messages, keys and links for guests stay as they are now, and so does the address from outside. Pictures that came since stay. On another computer the copy brings everything, its devices, too; who had joined there with full rights still has them, all others sign in once more. The address from outside comes switched off, because another place has other proxies; one that was already set there stays.

## Other screens
A Chromecast, a DLNA TV or an AirPlay screen fetches what it plays by itself, without a token and for anybody in the network to see. So it gets a ticket. `apps/cast` finds the screens and is their remote, for apps and for Home; its top comment says how it is used. (The calls below are what it needs of Home.)

`POST /v1/tickets`, with the token of the device:
- `{who, items, profile, mimes, words, stream, sound?, subtitle?}`. `items`: up to 50 of `{item, file?}` (a title of the library) or `{sid, kind, id}` (a channel or a film of a service), one after the other. `profile`, `mimes`, `words` and `stream` are those of `Player::plays()`: the `DeviceProfile` of `PlaybackInfo`; the kinds of files the screen names itself; `vtt`, `srt` or empty, which subtitles it draws; and whether it knows no lists of pieces. `sound` and `subtitle` are the `Index` of the streams, for the first item. A subtitle that the screen does not draw goes into the picture.
- It answers `{until, items: [{id, url, mime, form, sort, title, line, picture, ms, words: [{url, form, name, language}], again}]}` in the same order. `form` is `file`, `ts` or `mp4` (a list of pieces of that kind) or `stream`; `sort` is `film`, `song`, `photo` or `live`; `ms` how long it is, 0 when nobody knows. `Item::read` of `apps/cast` takes each of them. What this person may not see is 403 `{"why":"limit"}`, as everywhere.
- `DELETE /v1/tickets/<ticket>` ends one.
- `"own": true`: the device plays it itself, because its player can send no token, as on a TV of LG or Samsung, or because it holds songs ready with the screen off. For one channel (`kind` 0), or for songs and photos, up to 50 together; a film is 400 `own`, since it has addresses of its own under `/media` (library.md). `url` and `picture` are paths then, with that of the address in front, below whatever address the device reached Home by; so it works on a computer without any network, and away from home by the address of one's own that the admin allowed, by no other. No other page may read it (no CORS), and nothing for DLNA is in its head. `until` says how long it lives: a channel 10 minutes after its last use, a song or a photo 12 hours, because nobody asks for a song that waits its turn. A device has 3 channels and 100 songs and photos at most, counted apart; the oldest goes. It ends like every other ticket (below), and also when the minutes of the day are over on a TV for which Home counts them. Guests and programs with a key get none: 403 `own`. Any other ticket is for screens at home: asked for from outside it is 403 `away`.
- `kind` is 0 for a channel and 1 for a film. `who` may be left out: then it is the person of the device, and for a device of the whole home the admin. The web app asks the same over its line (`home_ask`), as whoever watches there. With `own` it plays by itself, too: a page may only play what comes from its own address.
- All items get a ticket or none does. Beside `limit` it says 404 `item`, `file` or `service`; 409 `form` when a service has something in a way that nothing can be made of; 502 `stream` when the service does not answer; 503 `ffmpeg` when it would have to be made and Home has no ffmpeg, and 503 `address` when Home knows no number of its own in the home network.

What is made: a title of the library becomes whatever the screen takes, like in `PlaybackInfo`; a song becomes one file (AAC in mp4). A photo is a JPEG or PNG of at most 1920 points. A film of a service is looked at first and goes to the screen as it is when it fits; otherwise it is made, as one of the library. A channel that comes as MPEG-TS is passed on as one long answer, or cut into a list of pieces for a screen that wants those; the service sees one connection. Its picture or its sound is only made anew when `profile` does not name it, such as HEVC for a screen with H.264. A channel that comes as a list goes to screens that know lists, and to all others as one long answer. What is made takes a place of the converter: 503 `ffmpeg` without one, 503 with the words of Home when all are taken. In a browser channels are not made anew.

**A ticket** is 32 hex by chance, `/s/<ticket>/...`, and is all that a screen needs. It works for one title, for what was made ready for that screen, its picture and its subtitles, and for nothing else: no list, no other title, no record. It ends 12 hours after its last use, with `DELETE`, when its device or its person is removed, and when a new limit forbids the title. It is never written into a log. The login of a service is never in an address: Home fetches it, as for a browser.

**The addresses** are for simple machines:
- `http://`, the number of Home in the home network, not a name (a Chromecast asks Google for names) and not `127.0.0.1` or a Tailscale address. No redirects, nothing behind a `?` (some TVs cut it off), and a true ending: `/s/<ticket>/play.mp4`, `/list.m3u8`, `/2.vtt`, `/picture.jpg`.
- `GET`, `HEAD` and `OPTIONS`; `Range` for files, with `Accept-Ranges: bytes`.
- On everything: `Access-Control-Allow-Origin: *`, `Access-Control-Allow-Headers: Content-Type, Accept-Encoding, Range`, `Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges`. Without them a Chromecast plays no pieces and shows no subtitles.
- `Content-Type` is `mime`. For a file Home takes the word out of `mimes` that means the same: `video/x-mkv` where the screen says so, else `video/x-matroska`. Lists are `application/x-mpegurl`, subtitles `text/vtt` or `text/srt`, always in UTF-8.
- For DLNA: `transferMode.dlna.org: Streaming` (`Interactive` for a photo), and `contentFeatures.dlna.org: DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000`, with `OP=00;DLNA.ORG_CI=1` for a stream. When a Samsung asks with `getCaptionInfo.sec: 1`: `CaptionInfo.sec: <address of the subtitles>`.
- **A stream** (`stream` was true and the file does not fit) is one long MPEG-TS: the pieces that the converter makes, one behind the other, without `Content-Length` and not in chunks, with `Connection: close`. It begins at `/s/<ticket>/from/0/play.ts`; `again` is the same with `{ms}` in the place of the 0, for moving in it. When the screen hangs up, the converter stops after a while.

**Who holds the remote.** The screen goes on when the phone sleeps. A Chromecast has the whole queue; a DLNA screen knows only the next item, and nobody writes down where somebody is as long as no `Player` is open. So Home holds it: it is always there, it writes `seen|`, and any device at home can be the remote. `hello` has `"screens":true` when it can. An iPhone may not search by itself without a permission from Apple; then Home does. Where Home finds nothing (Docker without the network of the host), a phone finds the screens and holds the remote itself, with the same `apps/cast` and with tickets.

| Call, with `?who=<person>` as in [Watching together](#watching-together) | What it does |
| --- | --- |
| `GET /v1/screens` | `{"screens":[{"id","way":"chromecast\|dlna\|airplay","name","maker","model","sound_only","apple","now"}],"looking":true}`: those known, at once. The first call begins a search of 4 s: ask again each second while it is `looking`. `now` is what plays there by Home, as below, else null. `apple` ones only play with Apple's own button |
| `POST /v1/screens/<id>/play {"items","from","sound","subtitle"}` | plays there. `items` are those of `/v1/tickets`, the one to begin with first; `from` in milliseconds. Home makes the tickets itself. Answers as `now` once the screen has it |
| `POST /v1/screens/<id>/tell {"do","to"}` | `pause`, `go`, `stop`; `to` (milliseconds), `volume` (0 to 1), `mute` (true or false), `words` (a place in `words`, or null for none), `item` (a place in `items`) |
| `GET /v1/screens/<id>/now?since=<n>` | `{"n","screen","name","state","away","volume","muted","who","why","item","ms","length","words","items":[{"id","title","line","ms","sort","words":[{"name","language"}]}]}`, as soon as `n` is another one, at the latest after 10 s. While it is `playing` the time goes by without news: count on from `ms` |

- `state`: `idle`, `loading`, `playing`, `paused`, `ended`, `failed`, or `other` when somebody else took the screen. `away`: it does not answer just now. `volume` is null when it cannot be changed. `id` of an item is that of the call, or `<sid>:<kind>:<id>`.
- Home writes `seen|` for the one who began it: every 10 s, at a pause, when it ends or another film begins. So the device that is the remote writes nothing and counts no minutes.
- Limits: what `who` may not see is not played (403 `limit`). Somebody who may not see what plays hears only `{"state","hidden":true}`, may not touch it (403 `limit`) and does not take the screen (409 `busy`). The minutes of the day and the time of the evening count here, too (`used|<who>|<date>|<number of Home>`): 403 `time`, and what plays ends with `"why":"time"`, or `"limit"` when it is not for them any more or the device that began it was let go.
- Errors: 404 `screen` (not found, look again), 404 `idle` (nobody plays there by Home), 502 `screen` (does not answer), 409 `form` (it cannot play this), `cannot`, `other`, `apple`; 403 `away`: from outside nobody plays on a screen of the home; and those of `/v1/tickets`.
- When Home starts anew, the tickets are over and the screens stop.
- `HOME_SCREENS=off` searches for none.

## Watching together
The same title at the same time on several devices, at home or away. Home keeps the room: who is in it, where it is, and for whom it waits. Rooms are only in memory; when Home starts anew, everybody watches on alone. There is no chat. The part of Home is `apps/home/together`, which also has the rules for a device (`follow.rs`).

**Calls.** `hello` has `"together":true` when Home can do this. All need the token and `?who=<person>`; without it the call is for the one who signed in on the device, or the admin. Somebody who signed in on a device is only themselves there (403 `own`), a device of the whole home and that of an admin may name anybody. Every good one gives the whole view, so an answer never has to be put together with an older one:
`{"mark":7,"now":<ms>,"room":{...}|null,"asks":[{"room","from":"<who>","title":{...},"people":["<who>"]}]}`

| Call | What it does |
| --- | --- |
| `GET /v1/together` | the view; with `&mark=<n>` as soon as its mark is another one, at the latest after 10 s |
| `GET /v1/together/now` | `{"now":<ms>}`, only for comparing the clocks |
| `POST /v1/together {"title":{...},"at":0,"ask":["<who>"]}` | begins a room and asks these persons |
| `POST /v1/together/<room>/in`, `/no`, `/out` | "Watch too", "Not now", "Watch on alone" |
| `.../ask {"ask":["<who>"]}` | "One more" |
| `.../pause {"at"}`, `.../go`, `.../to {"at"}` | anybody in it may |
| `.../title {"title","at","step"}` | the next episode, or another title. At the end all apps ask for it: the first counts, the others get 409 `{"why":"step"}` and already have it |
| `.../am {"is":"in"\|"loading","at","step","trip"}` | how it is with this device: at once when that changes and after every jump, else every 5 s |

- `title` is what the apps need to find it, at most 4000 bytes. Home itself reads `key` (`<sid>:<kind>:<xid>`, an episode with `|<season>x<number>`, as in the records), `ms` (its length), `live`, and for limits `group` (the category), `age` and `adult`. Of its own films Home looks all of that up itself. Of other services it only knows what the app says: with a limit for its category a title without `group` is not shown, and one without `age` counts as unknown. Never an address or a login in it: everybody opens it with what their own device may use.
- A room: `{"id","title","want","at","when","runs","step","waits":["<who>"],"people":[{"who","device","name","is":"in"|"loading"|"lost"}],"asked":["<who>"],"said":{"n","who","what"}}`. Times are milliseconds, `when` is by the clock of Home. While it `runs`, it is at `at` + (now - `when`), and before `when` still at `at`. `want` is what the button shows: with `want` and not `runs` it waits for those in `waits`.
- `said` is the last thing somebody did (`in`, `no`, `out`, `pause`, `go`, `to`, `title`). With another `n` than before, "Noor paused" stands beside the faces for a moment.
- `GET /v1/wait?...&together=<mark>&who=<person>` also gives `"together":<the view>` and answers at once when its mark is not this one. `&together=0` asks for the first one. A browser makes the same calls on its line, with `home_ask` and as whoever watches there; from its first one on it gets `["together",<the view>]` by itself.
- Errors: 403 `limit` (this person may not watch it; somebody asked who may not is left out without a word), 403 `asked` (nobody asked them), 404 `room` (over, or not in it: watch on alone), 409 `step` (ask again with what is there now), 409 `live`, 429 `many` (20 in a room, 50 rooms).
- Who gets a limit that does not allow the title, is removed, or whose device is let go, is out within a second.
- A device is in one room at a time. Another device of a person who is in needs no question.
- **A guest by link** ([Guests](#guests)) is a person, too, with `g` and 16 hex as `who`; everybody of the home has digits. The `id` of a link can stand in `ask`. There is no record `person|g...`: apps show the `name` in `people`, which is what the guest typed, and "A guest" where they have only the `who`. A guest may `in`, `no`, `out`, `am`, `pause`, `go`, `to` and `title`, but begins no room and asks nobody (403 `right`). It may only watch what is behind its link: a `title` that somebody in the room may not watch is refused for all (403 `limit`), so for the next film the guest has to be out first. When the link is over, the guest is out within a second.

**Waiting.**
- It begins when all who were asked said yes or no and are ready, after a minute without the rest, or at once when somebody presses play. All begin at the same moment: `when` is 0.7 to 3 s ahead, twice the slowest `trip`.
- When a device has nothing to show, the room stands where that one stopped and goes on by itself. It waits for a minute at most. After three times in five minutes it waits for that device no more.
- A device not heard of for 15 s is `lost`, and nobody waits for it; after 5 minutes it is out.
- Whoever comes later joins where the room is, and nobody stops for that. The others wait for it only once it has played for 10 s.
- After a jump or another title all are waited for again, so all begin at once.
- A pause takes the place of the one who pressed when that is at most 2 s from the room.
- A channel (`live`) has no place: nobody is waited for and nobody can jump (409 `live`); all see the same channel, as it comes to them.

**Clocks.** `sent` and `got` by the device's own clock, which must not be one that is set meanwhile: `trip = got - sent`, `ahead = now - (sent + trip / 2)`. Of the last eight within ten minutes the one with the shortest `trip` counts. `/now` is asked three times at the start and then once a minute. The `now` in other answers is not used for this.

**What a device does**, four times a second or more, with `to` the place of the room now and `d` its own place less `to`. Its own place is the middle one of the last five looks. The first line that fits counts:
1. A `step` it has not done: jump to `to`, and when the room runs, as much further as a jump took it the last times (`cost`, 1 s at first, 5 s at most).
2. Loading: nothing.
3. The room stands or begins in a moment: jump to `to` when more than 2 s away, else stand still.
4. More than 5 s ahead, or more than 1 s behind (2 s for a player without speeds): jump as in 1.
5. More than 1 s ahead, or standing and more than 25 ms ahead, or without speeds more than 0.5 s ahead: stand still, the others come.
6. Up to 80 ms, or up to 25 ms while it corrects, or without speeds: play as it is meant.
7. Else 1 % faster or slower for each 100 ms begun, 5 % at most, with the pitch kept.

`apps/home/together/tests/together.json` has examples for all of it; `tests/together.py` writes them.

### Who watches, and what was watched
Home keeps for a year who watched what, and shows it only to admins. It hears of it in three ways: from apps made for Jellyfin (`/media/Sessions/Playing`), from what a LectusPlay app says, and from the records `seen`. The records alone do not know the device, and nothing of TV channels.

- `POST /v1/playing {"name","sub","season","episode","live","at","length","paused","way","who"}` is for every device that is in (in the browser app through `home_ask`): what it plays now, on starting, about every half a minute, and when it is paused or goes on. `name` is the film, the show or the channel, `sub` the name of the episode or what is on; `at` and `length` are seconds, `way` is `direct`, `sound` (only the sound is converted) or `converted`. `{}` says that it ended; after two minutes of silence Home takes it for ended. `who` counts only from a device that may do everything; whoever signed in is always who they are.
- `GET /v1/care/watched?days=7&until=2027-01-16&who=3` gives `{"now": [{"who","person","device","name","sub","live","way","at","length","paused","since"}], "days": [{"day","people": [{"who","person","minutes","titles": [{"name","sub","live","from","minutes","device"}]}]}], "off"}`, the newest day first, without days on which nobody watched. All of the query can be left out. What was shorter than a minute is not kept.
- `PUT /v1/care/watched {"off": ["3"]}` leaves people out: nothing more is kept of them, they are not in `now` and in no message, and what there was is deleted. `DELETE /v1/care/watched?who=3` forgets what was watched by one person, without `who` by all.

### What happened
- `GET /v1/care/log?kind=&before=&count=` gives `{"entries": [{"t","kind","bad","what","with","words","todo"}], "more"}`, the newest first. `words` says what happened and `todo` what to do about it, both in English; `what` is a short name and `with` what stands in the words, so that an app can say it in another language. `kind` is `home`, `people`, `backup`, `library`, `recordings`, `disk`, `news` or `access`; `kind=bad` gives only what went wrong. The newest 2000 are kept.
- `GET /v1/care/help` gives `{"name","text"}`: a text for whoever helps, with the version, the system, how many devices, people and titles there are, disks and backups, and what happened. Names of people, devices, titles and folders, addresses, logins and keys are not in it.
- `GET /v1/care` gives `{"name","version","since"}`: which program this is, and since when it runs.
- `GET /v1/care/disks` gives `{"disks": [{"place","free","all","state"}]}` for the disks with the data, the backups and the recordings (`place`: `data`, `backups`, `recordings`; one disk comes once). `state` is `good`, `low` (less than 10 GB and less than a tenth) or `full` (less than 1 GB and less than a fiftieth). Home looks every five minutes and says in the log and in messages when it gets low.

### Messages
Home can send a message to an address when something happens, up to 20 of them.

- `GET /v1/care/hooks` gives `{"hooks": [{"id","name","form","to","events","on","waiting","key","last": {"at","ok","words"}}], "forms", "events": [{"id","words"}]}`. `to` is only the name of the server, because the rest of an address is often a key.
- `POST /v1/care/hooks {"name","url","form","key","events"}` makes one and gives it with its `secret`, which is shown only then. `PUT /v1/care/hooks/<id>` changes any of these and `on`; with an address on another server the `key` has to be given again. `DELETE` takes it away. `POST .../<id>/secret` makes a new secret. `POST .../<id>/test` sends a test at once and gives `{"ok","words"}`.
- `form` is `plain`, `discord` (the address of a webhook), `ntfy` (the address with the topic) or `gotify` (the address of the server); `key` is the token that ntfy or Gotify want.
- `events`: `plays`, `stops`, `new` (in the library), `recorded`, `record_failed`, `asks` (a device wants to join), `disk`, `problem`.

`plain` is a `POST` with `{"id","event","at","home","words","with"}`: `words` for people, `with` has the parts (`person`, `device`, `title`, `episode`, `year`, `free`, ...). The header `X-LectusPlay-Signature: t=<seconds>,v1=<hex>` is HMAC-SHA256 with the secret (its text as it is) over `t`, a dot and the body as it came; whoever takes it should refuse one whose `t` is minutes old. More fields may come. Any answer from 200 to 299 is good. With 408, 429, 500 and more, or no answer, Home tries again after 10 seconds, a minute and five minutes; the `id` stays the same. It follows no redirect and shows nothing of an answer but its number.

### Plug-ins
Small web services that an admin adds by their address. Home asks them and tells them things; nothing of them runs in Home. What a plug-in has to answer is in [plugins.md](plugins.md). 20 at most.

- `GET /v1/plugins` gives `{"plugins": [{"id","name","version","about","to","can","may","on","paused","last": {"at","ok","words"}}], "rights": [{"id","words"}]}`. `can` is what it asks for, `may` what an admin gave it, `to` only the name of its server.
- `POST /v1/plugins {"url"}` asks `<url>/plugin.json` and adds it, off and with no rights. The answer has its `secret`, which is shown only then. 400 `plugin` with `words` when it does not answer as it should, 400 `address` for an address that is none, or is here already.
- `PUT /v1/plugins/<id> {"may","on"}`: `may` can only have what is in `can` (400 `bad`). `on` ends a pause, too. `DELETE /v1/plugins/<id>` takes it away, with all it said about titles.
- `POST /v1/plugins/<id>/again` asks `plugin.json` once more. What it newly wants is in `can` and has to be given first; an answer ends a pause. `POST /v1/plugins/<id>/secret` makes a new secret.
- `GET /v1/rows?who=` is for every device that is in: `{"rows": [{"id","name","from","items": [{"id","kind"}]}]}`, the rows of plug-ins for one person. `id` is a title of Home's own library that they may see, `kind` is 1 for a film and 2 for a show, `from` the name of the plug-in. In the browser app it goes through `home_ask`.

Plug-ins are in the backup with their secrets (`care/plugins.json`), as messages are.

### Keys for other programs
A program at home gets a key of its own, and nobody's password. `docs/api.yaml` describes the calls (OpenAPI 3.1), and every Home gives it at `/v1/openapi` without a token.

- `GET /v1/care/keys` gives `{"keys":[{"id","name","rights","made","used"}],"rights":[{"id","words"}]}`. `POST /v1/care/keys {"name","rights":["read"]}` makes one and gives it with `key`, which is shown only then: Home keeps its hash. `PUT /v1/care/keys/<id> {"name","rights"}` changes it, `DELETE` takes it back; what it plays ends at once. It is over, too, when the admin who made it is none any more. 50 at most.
- Rights: `now` sees what plays, `read` sees the library, `play` plays, stops and changes what is seen and liked, and sees the library, `all` is everything an admin may.
- The key is sent like any token: `Authorization: Bearer`, `X-Emby-Token`, or `?api_key=`. It belongs to no person: `userId` or `who` names one, else it is the admin.
- With too little right: 403 `{"why":"right"}`. One that was taken back: 401. One place decides (`needs` in `care/keys.rs`), and a call nobody thought of there is for no key.
- No key, not even `all`, makes or changes keys, admins and logins, lets devices in, or stands for a device (`/v1/wait`, `/v1/playing`, rooms, downloads).
- A page of another address gets no answer, with a key or without: they are for programs.

## Guests
A link to one title, for so many days, for somebody without an account. It opens in any browser.

| Call, with the token of a device or on the line | What it does |
| --- | --- |
| `GET /v1/guests` | `{"guests":[{"id","item","name","sort","year","picture","by","made","until","most","opened","seen","now"}],"outside"}`: one's own links, for an admin those of all. `opened` 0: nobody opened it yet; `seen`: how often somebody watched for a minute or half of it; `now`: so many watch now |
| `POST /v1/guests {"item","days":3,"most":3}` | makes one: `{"id","link","outside","until","most"}`. 1 to 30 days, 1 to 20 who watch at the same time. The link is shown only now. `outside:false`: this Home has no address of its own on the internet, so the link works only at home or over Tailscale |
| `DELETE /v1/guests/<id>` | takes it back: whoever watches is stopped at once |

- `item` is a title of Home's own library: a film, a show with all its episodes, a season, an episode, an album, a photo; not a book (400 `kind`) and nothing of a TV service. Somebody with limits makes no links (403 `limit`). A guest sees at most what the one who made the link may see, and when that one leaves the home the link is over.
- The link is `<address>/g#<key>`. A browser does not send what is behind the `#`, so it stands in no log on the way; Home keeps only a hash.

What the page at `/g` (`page/guest.html`, `page/guest.js`) asks:

| Call | What it does |
| --- | --- |
| `POST /v1/guest {"key","name"}` | `{"token","who","device","from","until","title":{...,"parts":[...]}}`; 404 `link` when it is over |
| `GET /v1/guest`, `GET /v1/guest/picture/<item>/<look>` | the same without `token`; a picture |
| `POST /v1/guest/play {"item","profile","from"}` | a place to watch at, and a ticket: `url`, `words` and more as in `/v1/tickets`, the addresses without a computer in front. 429 `full` when as many watch as may |
| `POST /v1/guest/am {"at","length","paused"}` | twice a minute, in seconds; `{}` when it ended. A place where nothing was heard of for 150 s goes to the next one who wants it, and is told 409 `seat` |
| `POST /v1/guest/name {"name"}` | what the guest is called |
| `GET /v1/guest/wait?together=<mark>` | `{"together":<the view>,"names":{"<who>":"<name>"}}` as soon as the rooms are news |

The token is for these calls and those of a room, and for nothing else (403 `right`). It is only in memory: after a new start of Home the page opens the link again by itself. Among what plays now a guest is "A guest", with the name it typed as its device.

## Films on the server
Started with a folder, Home also gives its films: `GET /v1/films` lists them (for somebody with limits those that the library shows them, and the others are not there: 404), `GET /v1/film/<id>` streams one (ranges, bearer token or `?token=`), `GET /v1/film/<id>/subs/<n>` gives a subtitle file beside it.
`{"films":[{"id":"<16 hex>","name":"<file name without its end>","folder":"<folders above it, or empty>","ext":"mkv","size":<bytes>,"added":<ms>,"subs":[{"n":0,"name":"en","ext":"srt"}]}]}`

## Safety
Tokens are kept hashed, and a device sends its token only to an address that has proven to be Home. Plain HTTP is for the home network only: the program refuses callers that are not from a private, link-local, loopback or Tailscale (100.64/10) address, and the web app shows nothing before somebody has signed in. Data lies in one folder with mode 700.
