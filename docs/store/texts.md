# The texts for the stores

One text for both stores. Nothing in it names another company's app, a TV provider or a real film: both stores refuse that.

## Name

LectusPlay: Your Films and TV

## Subtitle, App Store (30)

Your own streaming service

## Short description, Google Play (80)

Your films, shows, music and live TV from home, on every screen. Free, no ads.

## Promotional text, App Store (170)

Live events first: open Live TV and see what is on now and later today, with one press to watch it.

## Keywords, App Store (100)

media,player,library,home,server,movies,shows,iptv,m3u,playlist,guide,epg,record,nas,cast,subtitles

## Description (4000)

LectusPlay turns the films, shows, music and channels you already have into your own streaming service.

It comes empty. You add your own films, a media server you run, or the playlist or login of a TV service you pay for. LectusPlay sells no channels and has none to give.

YOUR OWN FILMS
Put your films on a computer at home with LectusPlay Home, which is free too. They appear with posters, stories, cast and ratings on your TV, phone, tablet and computer. Stop on one and go on with another.

LIVE TV
See what is on now and later today: matches, races and fights from your own guide, and all your channels one press away. Go back to programmes you missed, record them, and watch two or four channels at once when your service allows it.

TAKE THEM ALONG
Download a film or the next three episodes from your own server, and watch without a connection.

FOR EVERYONE AT HOME
A profile for each person, limits for children with a PIN, and your phone as the remote of the TV.

MUSIC, PHOTOS AND BOOKS
They are in the same library, with words to your songs and books to read or to listen to.

PRIVATE
No account with us, no ads, no tracking. What you watch stays on your devices and on your own server.

FREE
Every feature, with nothing to buy inside. LectusPlay is open source under the MIT licence.

You need the right to watch what you add. LectusPlay works with media you own or may use.
Terms of use: https://anasdorbani.com/lectusplay/terms.html

## Category

Google Play: Video Players & Editors. App Store: Entertainment, second Photo & Video.

## For the people who check it

LectusPlay is a media player. It comes with no content and needs no account.

To try it: open the app, choose to add what you watch, then Playlist, and paste this link:
https://anasdorbani.com/lectusplay/sample.m3u
It holds seven free films of the Blender Foundation under Creative Commons licences. They appear in Movies.

The app connects to addresses the user types. These are often inside the user's own home and without a certificate; this is why plain connections are allowed, and why the app asks for the local network.

All films and teams in the screenshots are made up.

## Google Play: data safety

| Question | Answer |
|---|---|
| Does the app collect or share data? | No. Names of titles go to public databases to show a picture and a story; they are not tied to a person, and nobody keeps them for us |
| Is data encrypted on the way? | To public databases yes. To the user's own server as the user typed it |
| Can people ask to have data deleted? | There is none with us |
| Advertising | None |
| Content rating | No content of its own. Unrestricted internet: yes, by addresses the user adds |
| Foreground service | Downloads (data sync), music (media playback), playing to another device (connected device) |

## App Store: privacy and encryption

Data not collected. Encryption: only what the system gives (HTTPS), exempt.

## Pictures

`python3 docs/store/make.py` puts them in `out/store-pictures`, in the sizes the stores ask for. They are screens of the app with made-up titles and teams.
