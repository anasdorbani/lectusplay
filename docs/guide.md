# How to use LectusPlay

The whole manual, from the first start to the things you may never need. There is also a [list of every feature](../FEATURES.md).

- [What it is](#what-it-is)
- [Install it](#install-it)
- [Start for the first time](#start-for-the-first-time)
- [Add what you watch](#add-what-you-watch)
- [Find your way around](#find-your-way-around)
- [Watch live TV](#watch-live-tv)
- [Watch films and shows](#watch-films-and-shows)
- [Use the player](#use-the-player)
- [Search](#search)
- [People and the admin](#people-and-the-admin)
- [Keep your devices together](#keep-your-devices-together)
- [Use your phone as the remote](#use-your-phone-as-the-remote)
- [Make it yours](#make-it-yours)
- [Back up and move](#back-up-and-move)
- [Update LectusPlay](#update-lectusplay)
- [When something is wrong](#when-something-is-wrong)
- [Questions](#questions)

## What it is

LectusPlay is a player for TV that you already have: your own TV service, a playlist, a Jellyfin or Emby server, a folder of films, or a link. **It brings no channels, films, addresses or logins.** Without something of your own to add, it stays empty.

It runs on Fire TV and Android TV, on Android phones and tablets, on Windows, Mac and Linux, in a browser, and later on iPhone and iPad. It looks and works the same everywhere. Each device works alone. If you want, they [stay together](#keep-your-devices-together) at home.

It is free, and there is nothing to sign up for: the account you create stays in your house.

**The app or the browser?** On a computer you choose. The app plays every kind of film, can record and can use your folders. LectusPlay Home puts the same LectusPlay in your browser, for every computer in the house without installing anything there, and keeps your devices together. You can have both.

## Install it

Get it from the [download page](https://anasdorbani.github.io/lectusplay/download.html). It has one button for the device you are on, and the steps for each one:

- [Fire TV and Android TV](https://anasdorbani.github.io/lectusplay/download.html#tv), with the free Downloader app. You need no computer.
- [Android](https://anasdorbani.github.io/lectusplay/download.html#android)
- [Windows](https://anasdorbani.github.io/lectusplay/download.html#windows)
- [Mac](https://anasdorbani.github.io/lectusplay/download.html#mac)
- [Linux](https://anasdorbani.github.io/lectusplay/download.html#linux)
- [iPhone and iPad](https://anasdorbani.github.io/lectusplay/download.html#iphone)

**A Fire TV, from a computer.** If you know `adb`, this works too. Turn on ADB debugging in Developer options, and use the address of your own Fire TV:

```bash
adb connect 192.168.1.50:5555
adb install -r LectusPlay-TV.apk
```

**The wide tile.** Fire TV draws a small square icon for apps from outside its store. In a copy of the project, `sh tile.sh 192.168.1.50:5555` puts the wide purple tile there. Once is enough.

## Start for the first time

![The first page, with Get started and Sign in to my home](../site/pictures/desk-welcome.webp)

1. **Get started** asks what you watch. **Sign in to my home** is for when you have a server or LectusPlay on another device: sign in with your name and password and everything comes from there, see [Keep your devices together](#keep-your-devices-together).
2. Choose one of the six and fill it in. The next part explains each.
3. **Create your account.** Type a name and choose a colour and a character. A password is optional here: you need one only when you connect a server later, and the account then moves there as it is. Your lists load in the meantime, with a thin line and the number of titles found.
4. **Start watching** works as soon as the first titles are there.

If you close the app in the middle, it goes on at the same step. If your lists do not come, the page says why. Back lets you correct the login.

![Choosing a name, a colour and a character](../site/pictures/desk-person.webp)

## Add what you watch

![The six kinds: TV service, Playlist, Jellyfin or Emby, Folder, Link, From another device](../site/pictures/desk-add.webp)

You see this page at the first start. Later it is in Settings, TV services, with the plus. You can add as many as you like. They all come together in the same lists.

On a TV, typing is slow. Scan the code beside the form and type on your phone.

### TV service

For an **Xtream login**: a server address, a username and a password. Your service gives them to you.

**More than one address.** If your service gave you several, type them all in the address box with a space between them, or add them later in Settings, TV services, Addresses. LectusPlay uses the fastest one that works and moves to another when it stops. The dots say how each one does:

| Dot | Meaning |
|---|---|
| Orange | Being checked |
| Green | Works |
| Red | Does not work now. "Turned away" means the server hung up. Some do that to VPN servers |

### Playlist

For an **M3U** playlist. Paste its link. On phones, tablets and computers you can also choose a file. If your playlist does not bring a TV guide, add one in Settings, TV services, Guide link (XMLTV).

### Jellyfin or Emby

Servers in your home network show up by themselves. Otherwise type the address. Then sign in with your name and password there. With Jellyfin you can also use a code: confirm it on a device where you are signed in already (Quick Connect).

Its films and shows stand in the same lists as everything else. Where you stopped goes to the server and comes from it. What your device can't play as it is, the server converts. A smaller quality is in the player, under versions, in the lines that begin with Converted.

### Folder

On a computer: choose a folder of films. LectusPlay finds films and episodes by their file names, with the subtitles beside them. New ones appear by themselves.

On a TV, phone or tablet: the folder is the one of [LectusPlay Home](#films-on-lectusplay-home), so join that first.

### Link

One film or one channel with an address of its own. Give it a name if you like, and keep it in the list.

### Leave out what you never watch

In Settings, TV services, **Languages and categories** you leave out languages and groups. They are then gone from the whole app.

### Update, switch off, remove

Your lists stay on the device, also after a restart. They load again when you choose **Update now**, or by themselves when you choose how often. The TV guide renews itself.

Each service has a switch. Switched off, its channels and titles are gone from the app, but its login, lists and history stay for when you switch it on again.

## Find your way around

![Home on a laptop](../site/pictures/desk-home.webp)

**On a TV, computer or wide tablet**, the menu is the strip of icons at the left. On a TV, press Left at the edge of a page. With a mouse, point at it, and the names open.

**On a phone or an upright tablet**, the menu is the bar at the bottom. Search, settings and your picture are at the top.

- **Home** has the newest films and shows of your service at the top, then your rows: Continue, the channels you watch, Top 10 this week, films and shows for you, Soon in cinemas, On now, Films on TV tonight and more. A row without anything in it is not shown.
- **Continue** goes on at the same place and in the same version.
- **Soon in cinemas** shows films that are not in your service yet. The bell tells you when one arrives. It needs a [TMDB key](#add-free-keys).
- **More choices** for a title, channel or episode: hold OK or press Menu on a TV, hold your finger on it on a phone or tablet, right click on a computer. Remove from Continue is there too.
- **The ring** near the bottom of the strip shows loading. A tick means all is up to date. A yellow sign means something needs a look.

| | TV remote | Keyboard |
|---|---|---|
| Move | Arrows | Arrows |
| Open or play | OK | Enter |
| Go back | Back | Esc |
| More choices | Menu, or hold OK | Menu key |
| Play what is highlighted | Play/Pause | Play key |

## Watch live TV

![Live TV on a laptop](../site/pictures/desk-live.webp)

Live TV has three levels, from left to right: **groups**, **channels** and **programmes**. The picture plays on beside them.

- **On a TV**: Up and Down stay in a level, Right goes further, Left goes back. The first OK plays the channel with sound, the second lets the picture grow to the whole screen.
- **With a mouse or a finger**: press a channel to play it, press the picture to make it large. On a phone, pull the picture down to go back to the list.
- **The calendar** opens the programmes along the time. On a TV, Right from a channel does.
- **Languages** stand above the list when your channels have at least two.
- **The two arrows** switch between names and your service's own numbers.
- **The magnifier** finds a channel by name, number or **what is on**, such as a team or a show, now or in the next days.
- **Type a number** to go to that channel, on a remote or a keyboard.

![The programmes along the time](../site/pictures/desk-guide.webp)

| You want to | Do this |
|---|---|
| Record | More choices on a channel or a programme, then Record. Also for later ones |
| Be told when it starts | More choices on a later programme, Remind me |
| Watch something from earlier | Go back in the programmes and open it. Your service must keep past programmes |
| Start a programme again | From the start, or in the player More, Start over |
| Pause, or go back a little | As in a film. How far depends on the free room on the device |
| Keep a channel at hand | More choices, Add to favourites |
| See 2 or 4 channels at once | More choices, then watch 2 or 4 channels. Your service must allow that many screens |

**About recording.** LectusPlay must be open while it records, and a Fire TV must stay plugged in. Protected streams can't be recorded. On iPhone and iPad there is no recording, because the system stops apps in the background. A recording uses one screen of your service.

## Watch films and shows

![Movies on a TV](../site/pictures/tv-movies.webp)

Movies and Shows open with rows picked for you, then one row for each kind. At the top are three icons:

- **Filter**: kind, category, language, quality, year, rating and order.
- **The dice** picks one well rated title that you have not seen.
- **Search**, only in this part.

![The versions of a film](../site/pictures/desk-film.webp)

A title appears **once**, even if your service lists it in ten languages and qualities. They are all on its page, beside Play.

- For a **film**, your choice is kept for the next time.
- For a **show**, it holds for every episode. If that version does not have an episode, it comes from another one.
- **While you watch**, the HD icon changes the version. It goes on from the same place.

The page also has a trailer, the heart for My list, the marks of critics, reviews, and more like this.

![The page of a show](../site/pictures/desk-show.webp)

## Use the player

![The player on a TV](../site/pictures/tv-player.webp)

It is the same on every device. The poster, name and story stand above a thin line. The icons are always in this order: versions, sound, subtitles, episodes or channels or more like this, and more.

### With the remote

| Key | What happens |
|---|---|
| OK, Play/Pause | Pauses and shows everything. Again plays |
| Left, Right | 10 seconds back or forward. Hold for more, and it lands when you let go |
| Down | To the icons, without a pause |
| Up | Episodes, channels, or more like this |
| Back | Hides everything, then leaves |
| Rewind, fast forward | 30 seconds back or forward |
| Channel keys, numbers | Another channel |

Settings, Remote changes what Up and Down, OK, and rewind and fast forward do.

### With a finger

| Gesture | What happens |
|---|---|
| Tap | Shows or hides everything |
| Double tap at the left or right | 10 seconds back or forward |
| Drag along the line | To another place |

### With a mouse and a keyboard

| Press | What happens |
|---|---|
| Click, Space or K | Pause and play |
| Double click, F | Whole screen |
| Left and Right, J and L | 10 seconds back or forward |
| Up and Down, mouse wheel | Volume |
| M | Sound off and on |
| 1 to 9 | To 10 % up to 90 % of the film. On live TV, a channel number |
| N and P | Next and previous episode or channel |
| E | Episodes, channels, or more like this |
| C | Next subtitles, then off |
| < and > | Slower and faster |
| I | Network and picture |
| Page Up, Page Down | Another channel |
| Backspace | The channel before |
| Esc | Leaves the whole screen, then the player |

### Good to know

![Episodes over the picture](../site/pictures/tv-episodes.webp)

- **Skip intro, recap or credits.** A button appears at the top right when the file or your service says where they are. If not, mark them once for a show: More, then Intro, Recap or Credits.
- **Next episode.** At the end a button fills up, then the next one starts. Settings, Player turns it off.
- **Subtitles.** Choose from the ones in the file, or **Find online**. Size, colour and place are there too. If they come too early or too late: Timing.
- **Speed, picture shape and sleep timer** are in More.
- **Small window**, on Android, keeps the film in a corner while you do something else.
- **Is it my internet?** The lighter stretch on the line is loaded already. More, **Network and picture** shows the speed, what the film needs, and every stop.
- **Play on the TV**, in More on a phone or computer, sends what you watch to your TV.

## Search

![Search on a laptop](../site/pictures/desk-search.webp)

Search in the menu covers films, shows, channels and what is on. The icons beside the box narrow it down.

It finds the exact title first, then titles that start with your words or have them inside. Actors, directors and kinds such as "horror" work too, if your service sends them. On a TV, **Voice** and **Phone** are right under the box.

## People and the admin

![Who's watching, with four people](../site/pictures/who.webp)

Up to six people can use LectusPlay, each with their own picture, list, favourites, history and place in every film. Choose your picture at the start, or change person with the picture in the menu.

**The first person is the admin.** Only the admin sees TV services, Your devices and People in Settings. The admin adds and removes people and decides what each one sees. "Make admin" hands that over.

![What the admin sets for a person](../site/pictures/desk-admin.webp)

In Settings, People, choose a person. Then:

| Setting | What it does |
|---|---|
| TV services | Which services they see |
| What they see | Which groups of channels, movies and shows. **New groups** says what happens with groups that come later |
| Age | The highest age: 0, 7, 12, 16 or 18. You choose whether titles of unknown age are shown |
| Time | Time a day, and the hour when watching ends |
| Password | With it they sign in on [a new device](#connect-the-others) |
| PIN to come in | Asked whenever the app is opened as them |
| Recording, May change settings | On or off |

- The **eye** shows the app as that person has it. Back ends that.
- The **pencil** changes name and picture, the **bin** removes the person.
- What somebody may not see is nowhere for them: not in lists, not in search, not on the phone remote. Nothing says that something is hidden.
- The first limit asks the admin for a PIN. Without one, everybody could come in as the admin.

**For a child**: turn on "For a child" when you add the person. They start with titles up to 12, without recording and without Settings beyond their look and subtitles. Adult titles are never shown.

![The page when the time for today is over](../site/pictures/phone-over.webp)

**When the time is over**, a small note comes 5 minutes before. Then the app says that it is enough for today. "30 minutes more" asks for the admin's PIN.

These limits keep children and guests on the right side. They do not protect against somebody who controls the device itself.

## Keep your devices together

![The list in Settings, Your devices: a Fire TV, a MacBook and an iPhone, with when each was last there](../site/pictures/desk-devices.webp)

Stop a film on the TV and go on with the phone, at the same second. This works through **LectusPlay Home**, a small free server on a computer in your house. Everything stays in the house. If you don't want it, skip this part: every device also works alone.

### Set up the server

![Your devices on a computer: Use this computer as the home, and Put it on a server](../site/pictures/desk-here.webp)

**The best place** is a computer that is always on: a server, a NAS or a Raspberry Pi. There it is one command, with Docker or without. The [download page](https://anasdorbani.github.io/lectusplay/download.html#home) has it for Linux, Windows, Mac and Docker.

**The quickest way** is a device you have already. In LectusPlay on it, open Settings, Your devices, and turn on **Use this computer as the home**; a TV, a tablet or a phone can do it too. The others stay in step while that device is on. On a computer, an iPhone and an iPad LectusPlay must be open there.

### Make your account

Open the server's address with `:18333` behind it in any browser, such as `http://192.168.1.20:18333`. **That is LectusPlay itself**, with the same pages as on your devices. Create your account with a name and a password of at least 6 characters: you are the admin. Then add your TV service, and start watching.

In Settings there you also find:

- **People.** Add each one with a name, a password and a picture. Choose which services they see, and whether it is a child.
- **TV services.** You type them once; every device gets them.
- **Your devices.** It shows which ones are in, lets new ones in, and shows a code for one where typing is hard.

All of this is the same in the app, so use whichever is nearer. Did you use LectusPlay on a device before? Connect that one first: its account, services, people and lists go to the server.

A computer with the app that is the home opens LectusPlay in browsers too, while the app is open. A TV, tablet or phone that is the home keeps your devices together, but gives nothing to browsers.

### What a browser plays

Most films and channels play as they are. Two things depend on the browser:

- **The sound.** Browsers cannot play Dolby and DTS. The server changes it while you watch and leaves the picture as it is. The Docker image has what it needs for that. The program without Docker, and the app, use `ffmpeg` when it is installed on that computer; without it you see the picture and a line that says so.
- **The picture.** 4K films are often H.265, which plays only where the browser and the computer know it. Very old kinds, such as AVI and MPEG-2, do not play in a browser. LectusPlay tells you, and the app plays them.

The subtitles inside a film, recording and Play on the TV are only in the app.

### Connect the others

![Signing in with a name and a password](../site/pictures/desk-signin.webp)

On a new device, choose **Sign in to my home** at the first start, or Settings, Your devices, Sign in. There are four ways. One is enough:

- **Name and password.** The device opens as you.
- **A phone or tablet scans.** Open Settings, Your devices on a device that has joined, and point the phone's camera at the code there.
- **A TV or computer is scanned.** It shows a code; on a computer it is behind Use my phone. Point the camera of a phone that has joined at it. Or press **Let it in** in the small notification that shows up on every device where LectusPlay is open. The same two digits stand on both. While a film plays on a TV, press Menu on the remote first; the film goes on.
- **Six digits.** A device that has joined shows them under Type a code. They are good for 5 minutes.

**Notifications.** A device that wants to join, or has just joined, shows as a small notification at the top, also over a film. It goes away by itself. Put it away without an answer and the question is still in Settings, Your devices, for its five minutes. When LectusPlay is open but not in front, a phone or computer shows a notification of the system instead; it asks for your permission after you let in the first device.

- LectusPlay uses no push service, so an app that is closed hears nothing. Android stops an app in the background after a while. An iPhone does it within seconds, unless sound is playing.
- In a browser it shows in the page, and in the title of its tab.
- **Too many?** Settings, Your devices, Notifications turns them off on this device. The question is then only in that list.

![Another device asks to come in, with the same two digits on both](../site/pictures/desk-allow.webp)

The admin gives each person a password, on the page of the server or in Settings, People. It is for your own house only, and the password never leaves the device, not even inside the house. **Forgot it?** The admin sets a new one. The admin forgot it: open the server in a browser and let it in from a device that is signed in, or make a new password [on the computer itself](../apps/home/README.md#set-it-up).

### Choose what stays together

In Settings, Your devices: progress and history, My list and favourites, TV services with their passwords, and settings. Settings are off at first. People and their limits always go along.

When the server is off, everything works as before. The devices catch up when it is back.

### Films on LectusPlay Home

Give the server a folder with films, and every device can watch them: Add what you watch, Folder. With Docker, put `-v /your/films:/films:ro -e HOME_FILMS=/films` into the command, before the name of the image. The program takes it at the end: `install --films /your/films`. A subtitle file counts when it has the same name as the film: `Nosferatu.mkv` and `Nosferatu.en.srt`.

### The apps, from your own server

Open the address of the server in any browser, such as `192.168.1.20:18333`. The page has LectusPlay for the device you are on. That is also the shortest way to a second TV: type it in Downloader.

### Away from home

It works over Tailscale: type the server's Tailscale address in Settings, Your devices. Don't open the port to the internet.

## Use your phone as the remote

![The remote in a phone's browser](../site/pictures/phone-browser.webp)

1. On the TV, choose **Phone remote** in the menu.
2. Scan the code with your phone's camera. Both must be in the same Wi-Fi.
3. The remote opens in the phone's browser. There is nothing to install.

It has the arrows, the volume and the timeline, and a text box when the TV wants text. **Find** looks through your films and shows, **Shortcuts** goes to every place in the app, and **Set up** is for logins, keys and backups. The phone stays connected until you choose **Forget these phones** on the TV.

LectusPlay on a phone or computer has a remote too: the phone icon in the menu, or Settings, Phone remote. "Watch here instead" brings what the TV plays to you.

The remote works while LectusPlay is open on the TV. It can't switch the TV on.

## Make it yours

| You want to | Go to |
|---|---|
| Another colour | Settings, Look |
| Bigger subtitles, or another language | Settings, Subtitles |
| Jumps longer than 10 seconds | Settings, Player |
| Channels by number | Settings, Channels and guide |
| Up and Down to change the channel on a TV | Settings, Remote |
| No question who is watching | Settings, People |
| Websites with the arrows, on a TV | Websites in the menu, Add a site |

### Add free keys

Everything works without them. They add more, and each is free from its own website. Settings, Connected accounts:

| Key | What it adds |
|---|---|
| TMDB | Soon in cinemas, more suggestions, trailers, large pictures, viewers' reviews |
| OMDb | Marks of IMDb, Rotten Tomatoes and Metacritic for more titles |
| Trakt | Tells Trakt what you watch, and adds what others watch and write |
| OpenSubtitles, SubDL | More subtitles |

On a TV it is easiest with the phone: Phone remote, then Set up.

## Back up and move

**On a phone, tablet or computer**: Settings, Backup, **Save a backup**. To bring it back: **Open a backup**. A backup of the TV works here too.

**On a TV**: Settings, Backup, then scan the code with your phone. The phone saves the file, or sends one back.

The file has your services, lists, places and settings. **It also has your passwords. Keep it private.**

With LectusPlay Home you need this less, since your things are on two devices already. To save the server itself, copy its file `home.jsonl`.

## Update LectusPlay

LectusPlay looks for a new version once a day and says so on Home, with what is new. **Update now** gets it, checks that it arrived whole and installs it. **Later** asks again a day after. Settings, About has a switch for this and a button to look now.

**The server.** With `compose.yaml`: `docker compose pull`, then `docker compose up -d`. With the Docker command:

```bash
docker pull ghcr.io/anasdorbani/lectusplay-home
docker rm -f lectusplay-home
```

Then start it again as at first. Its data stays in the volume. Without Docker: get the new file and run it with `install` again.

Your services, lists and places stay. Don't remove the app before an update: that deletes them.

## When something is wrong

### The connection and VPN

| What you see | What to do |
|---|---|
| **Your service still counts your last connection** | A service with one screen can count the old connection for some minutes after the VPN reconnects. LectusPlay shows the time left and goes on by itself. To avoid it, connect the VPN before you start watching |
| **All addresses are red with a VPN on** | Your service may refuse that VPN server. Try another place in the VPN app |
| **Too many screens** | Somebody else watches with your login, or an old connection still counts. Close it there, or wait some minutes |
| **It stops to load** | More, Network and picture. If the speed is below what the film needs, choose a smaller version, or on a TV Settings, Player, Loading ahead, More |
| **The phone can't open the remote** | Are both in the same Wi-Fi? With a VPN on the TV, allow LAN connections in the VPN app and connect it again |
| **LectusPlay Home is not found** | Is it running? Open its address with `:18333` behind it in a browser. Is the device in the same Wi-Fi, and not in a guest network? With a VPN, allow LAN connections. On Windows and Mac, allow it in the firewall. Then type the address |

### Picture, sound and lists

| What you see | What to do |
|---|---|
| **Sound but a broken picture, on a TV** | More, Decoder, Software. Not for 4K |
| **A version does not open** | Choose another one beside Play. The one before plays on |
| **A title is missing** | Settings, TV services, Update now. Look at Languages and categories too: it may be left out |
| **Something is missing for one person** | The admin may have limited it: Settings, People |
| **Repeats you want to see** | Settings, Player, Hide repeats, off |
| **The tile on the Fire TV is small and square** | See [Install it](#install-it) |

### Something else

[Tell us](https://github.com/anasdorbani/lectusplay/issues) what you did and what you saw, with your device and the version from Settings, About. Leave out your logins and the addresses of your service: everybody can read it.

## Questions

**Where do I get channels?** Not here. LectusPlay plays what you already have, and we don't recommend services.

**Does it cost anything?** No. There are no ads either.

**What leaves my device?** Requests to your own service. Titles, to look up pictures, marks and subtitles at the [sources named in the README](../README.md#licences-and-sources). Once a day a question to GitHub about a new version. If you sign in to Trakt, what you watch. Nothing comes to us.

**Are my passwords safe?** They stay on your devices, and on your own server if you have one. On the device they are not encrypted, so somebody who controls it can read them.

**Do I need LectusPlay Home?** No. It is for keeping several devices together.

**When does it come to Google Play and the App Store?** Later.
