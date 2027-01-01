# Back up, move and update

At the end you have a copy of your services, lists, places and settings, or the newest version of LectusPlay.

## Save a backup

- **On a phone, tablet or computer**: Settings, Backup, **Save a backup**. To bring it back: **Open a backup**. A backup of the TV works here too.
- **On a TV**: Settings, Backup, then scan the code with your phone. The phone saves the file, or sends one back.

**The file also has your passwords. Keep it private.** Your films are not in it: copy those yourself.

## Let it happen by itself

On a phone, tablet or computer: Settings, Backup, **Automatic backup**. Choose where it goes:

- **A folder**, on a computer, iPhone or iPad. It can be one that iCloud Drive, Google Drive or Dropbox keeps in step.
- **A file**, on Android: on the device, or in Google Drive.
- **A server with WebDAV**, such as Nextcloud or a disk at home.

Then type a password, or none. With one nobody else can open the backup, and **nobody can help when you forget it**. The first backup is made at once, then one every day or every week while the app is open. **Put one back** brings yesterday's again.

On a TV Settings, Backup, **Backup by itself** does it every day, on the TV itself or on a server with WebDAV. That file is not locked with a password.

Are you signed in to a home and look after it? Then this page is the backup of your home instead.

## Save the server

LectusPlay Home makes a copy of its data every week, and one before a new version starts. You can take one along as a file, and put one back: Settings, Home itself, Backup. More in [Look after your server](look-after.md#copies).

## Move to another device

[Sign in to your home](devices.md) on the new device, and everything is there. Without a home, open a backup on it.

## Update the app

LectusPlay looks for a new version once a day and says so on Home, with what is new. **Update now** gets it, checks that it arrived whole and installs it. **Later** asks again a day after. Settings, About has a switch for this and a button to look now.

Your services, lists and places stay. Do not remove the app before an update: that deletes them.

## Update the server

**Update LectusPlay Home first, then the apps.** From 0.3 to 0.4 it keeps a copy that the old version can still read.

With `compose.yaml`: `docker compose pull`, then `docker compose up -d`. With the Docker command:

```bash
docker pull ghcr.io/anasdorbani/lectusplay-home
docker rm -f lectusplay-home
```

Then start it again with [the same command as at first](home-setup.md#with-docker-on-linux-or-a-nas). Its data stays in the volume. Without Docker: get the new file and run it with `install` again, with the same choices.
