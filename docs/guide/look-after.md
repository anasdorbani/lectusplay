# Look after your server

What the admin finds in Settings under **Your home**: copies, who watches, what happened, and how LectusPlay Home converts films. It needs version 0.4 or later.

## Copies

Settings, **Home itself**, **Backup**. A copy has your people, lists, services and places. **Your films are not in it.**

- One is made every week, and one before a new version starts.
- **Make a copy now** makes one at once.
- **Take a copy along** gives you a file with a password. Without that password nobody can open it, also not you.
- **Put back** brings everything back as it was then. A copy of today is made first.

**The copies on the server are not locked, and the logins of your services are in them.** Best is a folder on another disk that only you can read.

## Converting

Settings, **Library** says how films are made smaller for a device or a slow connection. There you can test it, choose when it may prepare films, and set the largest size away from home.

- The Docker image has all it needs. Without Docker, LectusPlay Home gets FFmpeg when you allow it, up to 70 MB.
- **A graphics chip** makes it many times faster. With Docker you have to give it to the container: [compose.yaml](../../apps/home/compose.yaml) says how. We tried Intel chips only.

## Who watches

**Home itself** shows who is watching now, and what was watched in the last year. Only admins see it. You can leave out a person, or forget all of it.

## When something is wrong

- **What happened** is a list in plain words. **A text for whoever helps** has no names, titles or addresses in it.
- **Disks** says how full they are.

## For your own programs

- **Keys for programs**: each key may only do what you choose, and you can take it back.
- **News to other programs**: a message to Discord, ntfy, Gotify or your own address, such as when a film is new or a disk is nearly full.
- **Plug-ins** do more than that: they add rows to Home and fill in what is missing. See [Plug-ins](plug-ins.md).
- All calls are described in [api.yaml](../api.yaml).
