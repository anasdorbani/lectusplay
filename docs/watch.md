# Watches

LectusPlay on Apple Watch and on watches with Wear OS. Small, no video: a remote, what is on now, and reminders for matches. Both look and work the same; what they say to the phone is the same too.

## Who talks to whom

The watch talks to the phone, and the phone to the TV. Apple Watch uses WatchConnectivity, Wear OS the Wearable Data Layer. The native side of the phone app (Swift, Kotlin) answers the watch by itself, also when the app is not open: it keeps the last state and the way to the TV, in the Keychain or the Android Keystore. The pass of the TV never goes to the watch.

`lib/watch.dart` gives the native side what it needs over the MethodChannel `lectusplay/watch`:

| From Dart | What for |
|---|---|
| `state` (a JSON text, as below) | the newest state; sent when something changed, at most once a second |
| `link` `{host, port, pass, name}` or nothing | the way to the TV, kept safely; nothing forgets it |

| To Dart | What for |
|---|---|
| `do` (a JSON text, as below) | what the native side cannot do alone: the phone's own player, another screen, a channel while no TV is linked. Answers as below. |

## The state

```json
{"v": 1, "ready": true,
 "devices": [{"id": "tv", "name": "Living room", "kind": "tv", "sub": "Northlight", "there": true, "chosen": true}, {"id": "phone", "name": "Your phone", "kind": "phone", "sub": "", "there": true}],
 "now": {"title": "Northlight", "sub": "", "live": false, "paused": false, "at": 2400, "length": 5280, "told": 1798857000000},
 "resume": {"id": "film-3", "title": "Northlight", "sub": "48 min left"},
 "on": [{"id": "c3", "name": "Pitch One", "shows": [{"name": "Harbour City v Northgate", "from": 1798855200000, "to": 1798862400000}]}],
 "bells": [{"id": "m1", "title": "Lakeside v Eastferry", "one": "LA", "two": "EA", "oneColor": "#3f1d72", "twoColor": "#8a3c16", "channel": "c3", "on": "Pitch One", "from": 1798861500000}]}
```

`ready` is false until the phone app has a service. `on` holds at most 20 favourite channels, each with what is on and the next programmes of about 12 hours, so that the watch stays right without the phone. Times are milliseconds since 1970, places in a film are seconds. Without `length` there is no line. A key that is missing means nothing.

## What the watch asks

`{"do": "pause"}` (play and pause), `back`, `on` (10 seconds), `next`, `before` (channels), `louder`, `quieter`, `{"do": "device", "id": "tv"}`, `{"do": "watch", "id": "c3"}` (a channel on the chosen device), `{"do": "resume", "id": "film-3"}`, `{"do": "look"}` (only the state).

The answer is `{"ok": true, "said": "", "state": {…}}`. When something did not work, `ok` is false and `said` is one short sentence to show.
