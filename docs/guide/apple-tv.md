# Apple TV

At the end LectusPlay is on your Apple TV, and plays what LectusPlay Home has.

**This is new, and we have not tried it on a real Apple TV yet.** The app is built, and its talk with LectusPlay Home was tried on a Mac. Please [tell us](https://github.com/anasdorbani/lectusplay/issues) how it goes on yours.

**It is not in the App Store yet.** Until then it is installed from a Mac.

## What you need

- [LectusPlay Home](home.md) on a computer, in the same home network. The one inside the app of a phone or a TV has no films.
- An Apple TV HD or an Apple TV 4K, with tvOS 17 or later.
- A Mac with Xcode 16 or later and its part for tvOS, and an Apple account. A free one is enough; the app then runs for 7 days, and has to be put on the Apple TV again after that.

## Steps

1. On the Mac, get LectusPlay from [GitHub](https://github.com/anasdorbani/lectusplay): **Code**, **Download ZIP**, and open the ZIP file.
2. Open `apps/appletv/LectusPlay.xcodeproj` in Xcode.
3. On the Apple TV open **Settings**, **Remotes and Devices**, **Remote App and Devices**, and leave it open.
4. In Xcode open **Window**, **Devices and Simulators**, choose the Apple TV, press **Pair**, and type the code that the TV shows.
5. In Xcode press **LectusPlay** on the left, then **Signing & Capabilities**, and choose your account under **Team**. If Xcode says that the name of the app is taken, write another one under **Bundle Identifier**.
6. Choose your Apple TV at the top, and press the play button.
7. On the Apple TV, allow LectusPlay to look for devices in the network. Choose your Home, or type its address, such as `192.168.1.20`.
8. Scan the code on the TV with a phone that has joined, or press **Let it in** on a device where LectusPlay is open. You can also type a code, or sign in with your name and password.

## It worked when

The TV asks who is watching, or shows your movies and shows.

## What is there

Films and shows, your place in them on every device, the next episode, skipping the intro, search, your list, live TV with what is on now, the PIN of each person, and the limits for children. What the Apple TV cannot play, LectusPlay Home converts.

Sound, subtitles, versions and episodes are beside the line of the player. Hold the button on a channel to make it a favourite, and on an episode to mark it as seen.

**Not there yet:** music, photos and books, recording, programmes from earlier, and choosing the quality.

## If it does not work

- **It finds no Home.** On the Apple TV open **Settings**, **Apps**, **LectusPlay**, and allow the local network. Then type the address of Home.
- **The app does not open any more.** With a free Apple account it ends after 7 days. Press the play button in Xcode again.

## If you sign apps yourself

An unsigned file, `LectusPlay-AppleTV-unsigned.ipa`, is on the [page of downloads](https://github.com/anasdorbani/lectusplay/releases/latest), for those who sign apps themselves. It does not install without your own signature.
