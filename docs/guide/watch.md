# Watch

At the end your watch is a remote for your TV, shows what is on now, and tells you when your match begins. Nothing plays on the watch itself.

## What you need

- An Apple Watch with LectusPlay on its iPhone, or a watch with Wear OS 3 or later (a Pixel Watch, or a Galaxy Watch4 and newer) with LectusPlay on its Android phone.
- Your service in the app on the phone.
- For the remote: LectusPlay open on the TV, in the same Wi-Fi as the phone.

## Apple Watch

The watch app is part of the iPhone app. Until that is in the App Store there is nothing to install here. After that, the watch gets it with the iPhone app, or from the Watch app on the iPhone.

Open LectusPlay on the iPhone once, and connect it to your TV under **Phone remote**.

## Wear OS

The app is not in Google Play yet, so you put the file on the watch with a computer once.

1. On the watch, open Settings, About, Versions, and tap **Build number** seven times. Then open Developer options and switch on **Wireless debugging**.
2. On the computer, get [Android's platform tools](https://developer.android.com/tools/releases/platform-tools) and `LectusPlay-Wear.apk` from the [download page](https://anasdorbani.github.io/lectusplay/download.html#watch).
3. Choose **Pair new device** on the watch, and type what it shows: `adb pair ADDRESS:PORT CODE`
4. Then, with the address under Wireless debugging: `adb connect ADDRESS:PORT` and `adb install LectusPlay-Wear.apk`
5. Open LectusPlay on the phone once, and connect it to your TV under **Phone remote**.
6. Switch Wireless debugging off again. It uses a lot of battery.

## It worked when

LectusPlay on the watch shows the name of your TV and what it plays.

## What it can do

- **The remote**: play and pause, 10 seconds back or on, and for a channel the one before and the next. The crown changes the volume. The small TV button chooses another device.
- **On now**: swipe up for what your favourite channels show. Tap one, then **Watch on TV**.
- **Reminders**: the matches of the teams you follow are in the same list.
- **Your watch face**: a small field shows the next match. On Wear OS there is a tile too, and on an Apple Watch a card in the Smart Stack.

## Limits

- The phone must be near, or in reach of the watch over Wi-Fi.
- The watch cannot switch the TV on.
- Some TVs do not let apps change the volume. The watch says so.
- On Android a reminder can come a few minutes late, because the system puts them together to save battery.
- To forget the TV on the watch, choose **Forget the TV on my watch** under Phone remote on the phone.

## When it does not answer

- **Your phone does not answer**: is it on and near? On Android, LectusPlay on the phone and on the watch must come from the same place: both from this website, or both from Google Play.
- **The TV does not answer**: open LectusPlay on the TV. Then **Try again**.
- **No favourites yet**: tap the heart of a channel on the phone.
