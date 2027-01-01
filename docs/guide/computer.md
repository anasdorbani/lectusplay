# Windows, Mac and Linux

At the end the LectusPlay app is on your computer. The app plays more kinds of film than a browser, opens folders on the computer, and can record. If you want to install nothing, see [In a browser](browser.md).

## Windows

You need Windows 10 or later, 64-bit.

1. Get `LectusPlay-Windows.exe` from the [download page](https://anasdorbani.github.io/lectusplay/download.html#windows) and open it.
2. Windows does not know this app yet and shows a blue window. Press **More info**, then **Run anyway**.

## Mac

You need macOS 12 or later, on an Apple or Intel Mac. LectusPlay is not registered with Apple yet, so the Mac asks once more than usual.

1. Get `LectusPlay-Mac.dmg` from the [download page](https://anasdorbani.github.io/lectusplay/download.html#mac), open it, and drag LectusPlay into Applications.
2. Open LectusPlay. The Mac says that it could not check it. Press **Done**.
3. Open System Settings, **Privacy & Security**, scroll down, and press **Open Anyway** beside LectusPlay. Confirm with your password.

After that it opens like any other app.

## Linux

You need a 64-bit PC.

1. Get `LectusPlay-Linux.AppImage` from the [download page](https://anasdorbani.github.io/lectusplay/download.html#linux). For Debian and Ubuntu there is also a `.deb` file.
2. Make the AppImage executable, then open it:

```bash
chmod +x LectusPlay-Linux.AppImage
./LectusPlay-Linux.AppImage
```

## It worked when

LectusPlay opens and shows **Get started** and **Sign in to my home**.

![The first page, with Get started and Sign in to my home](../../site/pictures/desk-welcome.webp)

## Good to know

- The app opens a [folder of films](your-films.md) on this computer, without a server.
- **Small window** in the player's More makes the picture a small window over your other programs. Pull it anywhere, and press it twice to come back. On some Linux desktops (Wayland) it cannot stay on top by itself.
- It records while it is open, and [takes films along](downloads.md).
- The app itself can be the home for your other devices, while it is open: Settings, Your devices, **Use this computer as the home**. For films on every device at any time, use [LectusPlay Home](home.md) as a program of its own.
