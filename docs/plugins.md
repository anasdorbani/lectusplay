# Plug-ins for LectusPlay Home

A plug-in is a small web service of your own. An admin adds it by its address, sees what it wants, and decides what it may do. It runs wherever you like, in any language. Nothing of it ever runs inside LectusPlay Home.

`apps/home/plugins/example.py` is a whole one, in about 100 lines of Python without anything to install.

## What a plug-in can do

| Right | What Home does | In the app |
| --- | --- | --- |
| `events` | tells it when something happens: `POST /event` | Hear what happens |
| `people` | adds the names of people and devices to events and rows | Know who it was |
| `rows` | asks it for rows on the Home screen: `GET /rows` | Put rows on Home |
| `about` | asks it about titles that lack a description, a poster or a rating: `POST /about` | Fill in what is missing |

A plug-in gets no tokens, no logins, no addresses of streams and no places of files. It cannot add anything that plays from elsewhere: rows name only titles that are in the library already.

There is no right for subtitles yet. The apps look for subtitles themselves and do not ask Home.

## plugin.json

`GET <address>/plugin.json` says what it is. Home asks when it is added, and when an admin presses "Ask it again".

```json
{"name": "Short films", "version": "1.0", "about": "One row of short films for tonight.", "can": ["events", "rows"]}
```

`name` (60 characters at most) and `can` have to be there. `version` has 20 characters at most, `about` 300. Rights that Home does not know are left out; with none that it knows, the plug-in is refused. `people` alone is not enough, as it only adds to others.

Answer this one without a check of the signature: the first time Home asks, you do not have the secret yet.

An address is `http://` or `https://`, a server, a port, and a path if you like: `http://192.168.1.40:9100/films` makes `http://192.168.1.40:9100/films/plugin.json`. No name or password in it, and nothing behind a `?`.

## Who asks

When a plug-in is added, Home makes a secret and shows it once. Each request has this header:

```
X-LectusPlay-Signature: t=1799150400,v1=5f0c...
```

`t` is the time in seconds. `v1` is HMAC-SHA256 in hex, with the secret (its text as it is) as the key, over

```
<t>.<method>.<path with what is behind the ?>.<body>
```

such as `1799150400.POST./event.{"id":...}`, or `1799150400.GET./rows?who=1f0c2a9b7d3e4f50.` with nothing after the last dot. The path is the one of the request as it arrives, unless the address of the plug-in has a path of its own: then it is the part behind that. Refuse a request whose `t` is more than some minutes old, and compare without stopping at the first wrong letter (`hmac.compare_digest` in Python).

It is almost the signature of the [messages of Home](home.md), which sign only `<t>.<body>`.

## Rules for answers

- Status 200 to 299. An empty answer is good where nothing is asked back.
- JSON, 256 KB at most.
- All of it within 5 seconds. Home stops listening then, also when something still comes.
- No redirects: Home does not follow them.
- After 10 failures in a row Home pauses the plug-in and tells the admin why. It goes on when the admin switches it on again, or when "Ask it again" works.

More fields may come in requests. Leave alone what you do not know.

## POST /event

```json
{"id": "9f2c11aa0b3d4e5f", "event": "started", "at": 1799150400000, "name": "Lanterns, S1 E2", "title": "Lanterns", "episode": "S1 E2", "live": false}
```

| `event` | When |
| --- | --- |
| `started`, `stopped` | somebody plays something, or no longer |
| `added` | a title is new in the library; with `count` when many came at once |
| `recorded` | a recording is done |
| `joined` | a device joined, or somebody signed in on one |
| `limit` | the time of somebody is used up for today; who it is only with `people` |

`at` is in milliseconds. `name`, `title`, `episode`, `year`, `kind`, `live` and `count` are there when they are known. `person` and `device` come only with the right `people`.

Events come one after the other. Each is sent once: when a plug-in does not answer, that event is lost. 200 wait at most, for all plug-ins together, then the oldest are left out. Home never waits for a plug-in before it goes on.

People whom an admin left out of "What was watched" are in no `started` and no `stopped`.

## GET /rows

`GET /rows?who=1f0c2a9b7d3e4f50` asks for the rows of one person. `who` stands for a person: always the same one for this plug-in, and not their number in Home. With the right `people` there is also `&name=Ada`. With a new secret every `who` is a new one.

```json
{"rows": [{"name": "Short films tonight", "titles": [
  {"tmdb": 775, "kind": "movie"},
  {"title": "One Week", "year": 1920}
]}]}
```

- A title is found by its number at TMDB together with `kind` (`movie` or `show`, as they are counted apart there), or else by its name and year. The year may be one off. Without a year it is found only when there is one title of that name.
- What is not in the library is left out, and so is what this person may not see. A row with nothing in it is not shown.
- 5 rows at most, with 40 titles each. The apps show the first 20 of them.
- Home keeps an answer for 10 minutes, and asks again after a minute when it failed.

## POST /about

Asked only for films, shows and episodes where Home itself found no description, no poster or no rating: one title after the other, and about the same title not again for a week.

```json
{"title": "Lanterns", "year": 1974, "kind": "episode", "season": 1, "episode": 2}
```

`kind` is `movie`, `show` or `episode`; an episode has the title and the year of its show. The answer has what you know:

```json
{"about": "The keeper finds a boat without a crew.", "poster": "https://example.org/lanterns.jpg", "rating": 7.4}
```

- `rating` is out of 10.
- Home fetches the picture at `poster` once and keeps it. The address has to be on the internet, or on the same server as the plug-in.
- It is used only where something is missing. What somebody writes by hand, what stands in a file beside the film and what Home found itself always count more.
- When the plug-in is removed or loses this right, all that it said is gone.

Nothing: `{}`.

## Try it

```
python3 apps/home/plugins/example.py --port 9100
```

Add `http://<this computer>:9100` in LectusPlay under Settings, Home itself, Plug-ins. Copy the secret, and start the example again with `--secret <the secret>`. Then play something: `events.txt` has a line for it.

Is Home in a container? Then `localhost` is the container itself. Give the address of the computer in your network.

The calls with which an app adds and changes plug-ins are in [home.md](home.md).
