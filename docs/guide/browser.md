# In a browser

At the end you watch in a browser, on any computer in the house, with nothing installed on it. It is the same LectusPlay as the app.

## What you need

[LectusPlay Home](home-setup.md) on one computer at home. A computer that is the home through its LectusPlay app works too, while the app is open. A TV, tablet or phone that is the home gives nothing to browsers.

## Steps

1. Open the address of the server with `:18333` behind it, such as `http://192.168.1.20:18333`.
2. Sign in with your name and password. The very first time, you create the account there.

## What a browser plays

Most films and channels play as they are. For the others:

- **Your own films** are converted by LectusPlay Home while you watch, picture and sound. On a weak computer without a graphics chip a 4K film can be too much. See [Converting](look-after.md#converting).
- **Channels and films of a TV service:** only the sound is changed, such as Dolby. A picture that the browser does not know, often H.265, plays in the app.

The Docker image has what it needs. Without Docker, LectusPlay Home gets `ffmpeg` when you allow it in Settings, Library.

## Only in the app

- The subtitles inside a film. Subtitle files beside it do work.
- Recording on the device itself, and Play on the TV. Recording on LectusPlay Home works.
- [Taking films along](downloads.md).
- Opening a folder or a playlist file on the computer itself.

## Good to know

Our tests run in Chromium, the base of Chrome and Edge. We have not tried enough films in Safari to promise it.
