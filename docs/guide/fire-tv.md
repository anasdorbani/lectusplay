# Fire TV and Android TV

At the end LectusPlay is on your TV. You need no computer.

## What you need

- A Fire TV with Fire OS 6 or later, or an Android TV with Android 7.1 or later.
- The free app **Downloader**, from the TV's own app store.

**Not every Fire TV works.** Some newer sticks, such as the Fire TV Stick 4K Select, have Vega OS. They [take no apps from outside Amazon's store](https://www.aftvnews.com/sideloading-is-truly-dead-on-the-fire-tv-stick-4k-select-with-vega-os/), and LectusPlay does not run on them.

## Steps

1. Get **Downloader** on the TV.
2. Let it install apps. On a Fire TV: Settings, My Fire TV, Developer options, Install unknown apps, Downloader. If Developer options is not there: About, then press OK seven times on the name of your Fire TV. An Android TV asks you in step 4.
3. Open Downloader and type `anasdorbani.github.io/lectusplay/tv`. Do you have LectusPlay Home already? Then its address is shorter, such as `192.168.1.20:18333`.
4. Press **Download** on that page, then **Install**.

## It worked when

LectusPlay opens and shows **Get started** and **Sign in to my home**. With LectusPlay Home, choose the second: your films, people and places come with it.

New versions come by themselves later: LectusPlay says so on Home.

## From a computer, with adb

If you know `adb`, this works too. Turn on ADB debugging in Developer options, and use the address of your own Fire TV:

```bash
adb connect 192.168.1.50:5555
adb install -r LectusPlay-TV.apk
```

## The small square tile

Fire TV draws a small square icon for apps from outside its store. In a copy of the project, `sh tile.sh 192.168.1.50:5555` puts the wide purple tile there. Once is enough.

## Limits

- Films in a folder come through [LectusPlay Home](home.md). The TV does not open a disk or a network folder by itself.
- While it records, the TV must stay plugged in and LectusPlay must be open.
