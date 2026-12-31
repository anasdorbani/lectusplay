# Your films

At the end the films and shows in a folder stand in LectusPlay, with their names, seasons and subtitles.

## Two ways

- **For every device:** the folder of [LectusPlay Home](home.md). Films stay on that computer and play from there.
- **For one computer:** a folder on it, opened by the app. No server is needed.

## Share a folder with every device

1. Give the folder to LectusPlay Home. With Docker, put `-v /your/films:/films:ro -e HOME_FILMS=/films` into the command, before the name of the image. The program takes it at the end: `install --films /your/films`.
2. In LectusPlay, open **Add what you watch** and choose **Folder**. Later this page is in Settings, TV services, with the plus.
3. Choose the films of LectusPlay Home.

Your other devices get it by themselves once they are [connected](devices.md).

Home takes one folder, but looks through the folders in it. With Docker you can put several disks into one: `-v /disk1/films:/films/one:ro -v /disk2/films:/films/two:ro`.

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

## Pictures

Be ready for a plain list. LectusPlay does not fetch posters for the films in a folder.

- **A folder on a computer:** a picture beside the film is used. Call it `poster.jpg`, `folder.jpg` or `cover.jpg`, or give it the name of the film.
- **The folder of LectusPlay Home:** pictures do not come along yet. A film shows its name on a colour.

## It worked when

The films are in **Movies** and the episodes in **Shows**.

## Limits

- Films play from the server. They cannot be saved on a device for a trip without internet.
- Home sends a film as it is. If a browser cannot play it, [the app often can](browser.md#what-a-browser-plays).
- No music, photos or books.

Something is missing? See [My films or lists do not come](wrong-lists.md).
