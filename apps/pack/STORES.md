# Into the stores

What Google Play and the App Store need, once the features are done. Steps marked **owner** need the person who holds the accounts: agreements, identity and bank details are never filled in by a script.

## Google Play

| | State |
|---|---|
| The bundle for phones and tablets | Made by every run of `release.yml`, job "Android for Google Play" |
| The TV app | Needs a bundle of its own, its banner, and the form factor "Android TV" turned on in the Play Console |
| **owner** A personal account made after 13 November 2023 | [Needs a closed test](https://support.google.com/googleplay/android-developer/answer/14151465) first: at least 12 testers, all of them opted in for 14 days in a row. Then production is asked for. An older account skips this |
| **owner** Play App Signing | Decide before the first upload. People who installed the file from GitHub can only update from Play when both are signed with the same key |
| Forms | Data safety, age rating, who it is for, and a login or sample for the people who check it |

## App Store

| | State |
|---|---|
| The iPhone and iPad app | Built unsigned. Needs an App Store profile, then TestFlight |
| The Mac app | From the App Store it runs in a sandbox: folders of films need a permission that is kept, and that was not tried |
| **owner** App Store Connect | A new app, agreements, and the answers about privacy and encryption |
| What the check looks at | [Guidelines 5.2.2 and 5.2.3](https://developer.apple.com/app-store/review/guidelines/): what belongs to others needs their permission, and proof when asked. So the app is shown with its owner's own films and free ones, never with a TV service |
| Libraries | FFmpeg and mpv are used under the LGPL. Look at their terms for the App Store before the first upload |

## For both

- A page about privacy on the website: nothing is collected, and what is asked from TMDB, Trakt or OpenSubtitles when somebody turns it on.
- Pictures of a phone, a tablet, a TV and a computer with the sample library, never with real channels or posters that belong to others.
- A server for the people who check, with a few free films, for as long as they need it.
- The updates the app finds by itself must be off in both stores.
