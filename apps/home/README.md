# LectusPlay Home

A small program for a computer at home. It gives your films, shows, music, photos and books to every device, and keeps your TV, laptop, tablet and phone together: stop a film on one and go on with it on another, at the same place. Your list, favourite channels and TV services are the same everywhere too. Nothing leaves your house and there is no account anywhere else.

LectusPlay works without it. It is for your own files, and for homes with more than one device.

## Start it

Pick one. A computer that is always on is best: a server, a NAS, a Raspberry Pi.

**In the app, on a computer.** Settings, Your devices, "Use this computer as the home". It runs while LectusPlay is open.

**Docker**, on Linux or a NAS:

    docker run -d --name lectusplay-home --restart unless-stopped --network host -v lectusplay-home:/data ghcr.io/anasdorbani/lectusplay-home:latest

On Docker Desktop write `-p 18333:18333` in place of `--network host`. Or use [compose.yaml](compose.yaml): `docker compose up -d`. The image is for PCs and for ARM (64 bit).

**Linux**, without Docker (on ARM the file is `lectusplay-home-linux-arm64`):

    curl -L -o lectusplay-home https://github.com/anasdorbani/lectusplay/releases/latest/download/lectusplay-home-linux-x64
    chmod +x lectusplay-home && ./lectusplay-home install

**Mac:**

    curl -L -o lectusplay-home https://github.com/anasdorbani/lectusplay/releases/latest/download/lectusplay-home-macos
    chmod +x lectusplay-home && ./lectusplay-home install

**Windows**, in PowerShell. Windows asks once whether it may be reached from your network: yes, for private networks.

    curl.exe -L -o lectusplay-home.exe https://github.com/anasdorbani/lectusplay/releases/latest/download/lectusplay-home-windows.exe
    .\lectusplay-home.exe install

`install` copies the program to its place, starts it, and lets it start with the computer; nobody needs to be an administrator. `status` says whether it runs. `remove` ends it and keeps its data. For a newer version do the same again, with the same choices.

## Set it up

Open `http://<its address>:18333` in any browser, on a phone or a laptop. That is LectusPlay itself, the same as on your devices. Create your account there with a name and a password: you are the admin. Then add your TV service and start watching. In Settings you add the people at home, with a password each, and see which devices are in.

Then install LectusPlay on your other devices and sign in with the same name and password: everything is there.

Forgot your password? The admin sets a new one for somebody else in Settings. For the admin: make a new one on the computer itself: `lectusplay-home password NAME` (in Docker `docker exec -it lectusplay-home /lectusplay-home password NAME`).

## Get the apps

Open `http://<its address>:18333/get` on any device: it offers the app for that device. On a TV, install Downloader from the TV's own store and type the address without `/get` in it.

The files come from the newest release on GitHub. For devices without internet put them into the folder `apps` in its data, with their usual names, and a file `version` with the number in it.

## Your devices

Open LectusPlay, Settings, Your devices. It finds the computer by itself. Sign in with your name and password, or without typing:

- **Phone or tablet:** point its camera at the code on a device that has joined.
- **TV or computer:** it shows a code for your phone, or press "Let it in" in the notification on any device where LectusPlay is open.
- **Six digits:** a device that has joined shows them under "Type a code".

Away from home it works over Tailscale: Settings, Away from home shows the next step, and your devices find it by themselves.

## Choices

After the command, also after `install`, or as a variable (in Docker with `-e`):

| Command | Variable | What it is | If you leave it out |
| --- | --- | --- | --- |
| `--name` | `HOME_NAME` | the name devices see | LectusPlay Home |
| `--port` | `HOME_PORT` | the port | 18333. Devices only find it by themselves there |
| `--films` | `HOME_FILMS` | a folder with films. Give it several times for several folders, in Docker with `:` between them. More are added in Settings, Library | no films |
| `--data` | `HOME_DATA` | the folder for its data | `/data` in Docker, otherwise a folder of your own user |

A subtitle file next to a film counts when it has the same name: `Nosferatu.mkv` and `Nosferatu.en.srt`.

## Good to know

- Everything is in the folder for its data. The logins of your TV services are in it, so only this program may read it. A copy is made each week: Settings, Home itself, Backup.
- It never gets your password, only something to check it with.
- It only answers devices of your home network and Tailscale. Don't open its port to the internet: it speaks plain HTTP. With a domain and a reverse proxy of your own, [proxy](proxy/README.md) says how.
- Not every device can play every film. Home then converts the picture or the sound of your own films while they play, and the sound of a TV service in a browser. The Docker image has all it takes for that. Elsewhere Home uses the `ffmpeg` on the computer, or fetches one when you tell it to. With a graphics chip it is many times faster: `compose.yaml` says how a container gets it. More in the [guide](../../docs/guide/browser.md#what-a-browser-plays).
- To build it yourself: `cargo build --release` in this folder, or `docker compose up -d --build`. Run `../pack/web.sh` first, or it has no web app.
- How devices talk to it is in [docs/home.md](../../docs/home.md).
