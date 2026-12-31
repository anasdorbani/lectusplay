# In a browser

At the end you watch in a browser, on any computer in the house, with nothing installed on it. It is the same LectusPlay as the app.

## What you need

[LectusPlay Home](home-setup.md) on one computer at home. A computer that is the home through its LectusPlay app works too, while the app is open. A TV, tablet or phone that is the home gives nothing to browsers.

## Steps

1. Open the address of the server with `:18333` behind it, such as `http://192.168.1.20:18333`.
2. Sign in with your name and password. The very first time, you create the account there.

## What a browser plays

Most films and channels play as they are. Two things depend on the browser:

- **The sound.** Browsers cannot play Dolby and DTS. The server changes the sound while you watch and leaves the picture as it is. The Docker image has what it needs for that. The program without Docker, and the app, use `ffmpeg` when it is installed on that computer. Without it you see the picture and a line that says so.
- **The picture.** The server does not convert it. 4K films are often H.265, which plays only where the browser and the computer know it. Very old kinds, such as AVI and MPEG-2, do not play in a browser. LectusPlay tells you, and the app plays them.

## Only in the app

- The subtitles inside a film. Subtitle files beside it do work.
- Recording, and Play on the TV.
- Opening a folder or a playlist file on the computer itself.

## Good to know

Our tests run in Chromium, the base of Chrome and Edge. We have not tried enough films in Safari to promise it.
