# Set up LectusPlay Home

At the end LectusPlay Home runs on a computer at home, starts with it, and opens in every browser of the house.

## What you need

- A computer that is on when you watch.
- Your films on it, if you want to share films.
- Docker, or no Docker at all. Pick one way.

## With Docker, on Linux or a NAS

Put your own folder in place of `/your/films`. Without films, leave out `-v /your/films:/films:ro -e HOME_FILMS=/films`.

```bash
docker run -d --name lectusplay-home --restart unless-stopped --network host -v lectusplay-home:/data -v /your/films:/films:ro -e HOME_FILMS=/films ghcr.io/anasdorbani/lectusplay-home
```

On Docker Desktop write `-p 18333:18333` in place of `--network host`. There is also a [compose.yaml](../../apps/home/compose.yaml), which says how to give it the graphics chip. The image is about 150 MB to fetch, since it can convert films.

**A container sees only the folders you give it.** For music or photos in other places, give it those too: `-v /your/music:/music:ro`.

## Without Docker

It is one file. The word `install` lets it start with the computer. Nobody needs to be an administrator.

**Linux.** On a Raspberry Pi and other ARM computers the file is `lectusplay-home-linux-arm64`.

```bash
curl -L -o lectusplay-home https://github.com/anasdorbani/lectusplay/releases/latest/download/lectusplay-home-linux-x64
chmod +x lectusplay-home
./lectusplay-home install --films /your/films
```

**Mac**

```bash
curl -L -o lectusplay-home https://github.com/anasdorbani/lectusplay/releases/latest/download/lectusplay-home-macos
chmod +x lectusplay-home
./lectusplay-home install --films /your/films
```

**Windows**, in PowerShell. Windows asks once whether it may be reached from your network: yes, for private networks.

```bash
curl.exe -L -o lectusplay-home.exe https://github.com/anasdorbani/lectusplay/releases/latest/download/lectusplay-home-windows.exe
.\lectusplay-home.exe install --films D:\Films
```

`status` says whether it runs. `remove` ends it and keeps its data.

## Make your account

1. Open `http://localhost:18333` on that computer, or its address with `:18333` behind it on any other.
2. Create your account with a name and a password of at least 6 characters. You are the admin.
3. Your films come by themselves when you gave a folder above. Add more in Settings, **Library**, **Add a folder**. A TV service, a playlist or another server is added under **Add what you watch**.
4. In Settings, People, add the others at home, each with a password.

Did you use LectusPlay on a device before? Connect that one first: its account, services, people and lists go to the server.

## It worked when

LectusPlay opens in the browser of another computer. Then [connect your devices](devices.md).

## Choices

| Command | Variable for Docker | What it is |
|---|---|---|
| `--films` | `HOME_FILMS` | A folder with films. Give it again for each folder; in the variable, put `:` between them |
| `--name` | `HOME_NAME` | The name that devices see |
| `--port` | `HOME_PORT` | The port. Devices find it by themselves only on 18333 |
| `--data` | `HOME_DATA` | The folder for its data |

## Good to know

- The logins of your services are in its data. It makes a copy each week: see [Look after your server](look-after.md#copies).
- Do not open its port to the internet. For the way that works, see [Away from home](away.md).
- For a newer version, see [Back up, move and update](backup.md#update-the-server).
