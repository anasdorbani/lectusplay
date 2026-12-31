# The first ten minutes

At the end you play a film of your own on one device and go on with it on another, at the same place.

## What you need

- A computer that is on while you watch: a server, a NAS, a Raspberry Pi or a laptop.
- Films on it.
- A second device in the same home network, such as a TV or a phone.

## Your films, on every device

1. **Start LectusPlay Home** on the computer, with your folder. This is for Docker on Linux or a NAS. Put your own folder in place of `/your/films`. For Windows, Mac and a computer without Docker, see [Set up LectusPlay Home](home-setup.md).

```bash
docker run -d --name lectusplay-home --restart unless-stopped --network host -v lectusplay-home:/data -v /your/films:/films:ro -e HOME_FILMS=/films ghcr.io/anasdorbani/lectusplay-home
```

2. **Open it in a browser.** On that computer it is `http://localhost:18333`. On another one it is the address of the computer with `:18333` behind it, such as `http://192.168.1.20:18333`.
3. **Create your account**, with a name and a password. You are now the admin.
4. Your films come by themselves, with their names first and pictures after. More folders are in Settings, **Library**.
5. **Play a film** for a minute, then stop.
6. **Take the second device.** [Get LectusPlay](https://anasdorbani.github.io/lectusplay/download.html) for it, open it, and choose **Sign in to my home**. Use the same name and password.

## It worked when

The film stands in **Continue** on the second device, and goes on at the same place.

![Home on a laptop, with the row Continue](../../site/pictures/desk-home.webp)

## You have a TV login instead

You need no server for this.

1. Install LectusPlay and choose **Get started**.
2. Choose **TV service** and type the login that your service gave you. For a playlist, choose **Playlist**.
3. **Create your account**: a name, a colour and a character. The password is optional here. Your lists load in the meantime.
4. **Start watching** works as soon as the first titles are there.

On a TV, typing is slow. Scan the code beside the form and type on your phone.

![The six kinds: TV service, Playlist, Jellyfin or Emby, Folder, Link, From another device](../../site/pictures/desk-add.webp)

## You have one computer and no server

Install the app on that computer, choose **Get started**, **Folder**, and point to your films. You can add LectusPlay Home later: your account, services and places move there.

## When it does not work

- Close the app in the middle, and it goes on at the same step.
- Nothing in the list? See [My films or lists do not come](wrong-lists.md).
- The second device does not find the first? See [My devices do not find each other](wrong-devices.md).
