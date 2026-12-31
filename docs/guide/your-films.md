# Your films

At the end the films and shows in a folder stand in LectusPlay, with their names, seasons and subtitles.

## Two ways

- **For every device:** the folder of [LectusPlay Home](home.md). Films stay on that computer and play from there.
- **For one computer:** a folder on it, opened by the app. No server is needed.

## Share folders with every device

1. Give a folder to LectusPlay Home. With Docker, put `-v /your/films:/films:ro -e HOME_FILMS=/films` into the command, before the name of the image. The program takes it at the end: `install --films /your/films`.
2. Open LectusPlay as the admin. The films come by themselves, also on your other devices once they are [connected](devices.md).
3. **More folders:** Settings, **Library**, **Add a folder**. Choose the folder and what is in it: movies, shows, both, home videos, music, photos, books, audiobooks or podcasts.

With Docker, LectusPlay Home sees only the folders that the container has: one `-v` for each.

New files show up by themselves, mostly within half a minute. A file that you move or rename keeps your place in it.

## Open a folder on a computer

In the app, **Add what you watch**, **Folder**, **Choose a folder**. New films appear by themselves.

## Names that are understood

Films and episodes are known by the names of their files. The year helps.

| What | A good name |
|---|---|
| A film | `The General (1926).mkv` |
| A film in its own folder | `The General (1926)/The General (1926).mkv` |
| An episode | `First Light/Season 1/First Light S01E02.mkv` |
| A subtitle file | `Nosferatu.en.srt` beside `Nosferatu.mkv` |

Names with dots and marks such as `1080p` work too. LectusPlay takes them out and shows the quality as a version. Home gives these kinds of file: mkv, mp4, m4v, mov, webm, avi, ts, m2ts, mpg, mpeg and wmv.

## Pictures and stories

**From LectusPlay Home.** It looks in this order:

1. **What lies beside the film:** NFO files, and pictures such as `poster.jpg`, `fanart.jpg` or `folder.jpg`. Files from Jellyfin, Emby or Kodi are read as they are.
2. **Open sources**, without a key: Wikipedia, Wikimedia Commons, Wikidata and TVmaze. Shows and old films are found well. **Newer films rarely have a poster there.** A large library takes a while the first time.
3. **TMDB**, with a [free key](settings.md#add-free-keys) of your own in Settings, Library. It brings the most.

Not right? Open the film, **More**, **Change**: another name, story or picture. What you change stays. If LectusPlay is not sure which film it is, it asks in Settings, Library.

**From a folder on a computer**, without LectusPlay Home: only a picture beside the film. Call it `poster.jpg`, `folder.jpg` or `cover.jpg`, or give it the name of the film.

## It worked when

The films are in **Movies** and the episodes in **Shows**.

## When a device cannot play a film

LectusPlay Home converts it while it plays, picture and sound. In the player, **Quality** makes it smaller. A film goes out as it is when the device can play it.

You can also [take films along](downloads.md) and watch without internet.

Something is missing? See [My films or lists do not come](wrong-lists.md).
