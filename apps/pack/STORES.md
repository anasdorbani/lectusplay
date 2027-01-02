# Into the stores

What Google Play and the App Store need, once the features are done. Steps marked **owner** need the person who holds the accounts: agreements, identity and bank details are never filled in by a script.

## Google Play

| | State |
|---|---|
| The bundle for phones and tablets | Made by every run of `release.yml`, job "Android for Google Play" |
| The TV app | A bundle of its own (`app.lectusplay.tv`, job "TV" of `release.yml`, or `apps/pack/apk.sh tv-play`): without the right to install apps, and without updates of its own. **owner** turns on the form factor "Android TV" in the Play Console |
| **owner** A personal account made after 13 November 2023 | [Needs a closed test](https://support.google.com/googleplay/android-developer/answer/14151465) first: at least 12 testers, all of them opted in for 14 days in a row. Then production is asked for. An older account skips this |
| **owner** Play App Signing | Decide before the first upload. People who installed the file from GitHub can only update from Play when both are signed with the same key |
| **owner** The account | Before an app can be made, Google wants a real Android phone signed in to the Play Console app, and then the phone number |
| Forms | Data safety, age rating, who it is for, and a login or sample for the people who check it |

The TV app contains the audio decoder of the Jellyfin project under GPL 3.0. Google Play allows that; the source of this project is public and the licence is in the app.

## App Store

| | State |
|---|---|
| The iPhone and iPad app | Built unsigned, with the list of what it uses (`PrivacyInfo.xcprivacy`). Needs a certificate "Apple Distribution" and an App Store profile, then TestFlight |
| The Mac app | From the App Store it runs in a sandbox: folders of films need a permission that is kept, and that was not tried |
| App Store Connect | A draft with texts, pictures, categories, age rating and price (free). It is released by hand after Apple said yes |
| **owner** App Store Connect | The contact for the people who check, the copyright line, the countries, the rights to content, trader or not for the EU, and "Publish" for the answers about privacy |
| **owner** The name of the seller | Apple shows the legal name of a person, also of a sole proprietorship. [Trade names are not taken](https://developer.apple.com/programs/enroll/); only a legal entity with a D-U-N-S number can show its own name |
| What the check looks at | [Guidelines 5.2.2 and 5.2.3](https://developer.apple.com/app-store/review/guidelines/): what belongs to others needs their permission, and proof when asked. So the app is shown with its owner's own films and free ones, never with a TV service |
| Libraries | mpv and FFmpeg come as media-kit's LGPL 3 build, as frameworks of their own beside the app, so they can be exchanged; licence and source are named in Settings. VLC and others are in the App Store in this way, but LGPL 3 and the store's terms do not fit perfectly. **owner** decides whether that risk is fine |

## For both

- Done: the page about privacy, `docs/privacy.md` and [on the website](https://anasdorbani.github.io/lectusplay/privacy.html).
- Done: the texts, `docs/store/texts.md`, each within the length the stores allow.
- Done: the pictures, `python3 docs/store/make.py`, in the sizes the stores ask for. All films and teams in them are made up, and the pictures drawn by `docs/pictures/studio.py`.
- Done: no badges or logos of real teams and leagues, and no photos of events.
- Done: no live scores (the source did not allow apps), no subtitles from places that did not allow it, and no logos of streaming services or rating sites. Only TMDB's own, which it asks for.
- Done: [terms of use](../../docs/terms.md), in the apps and on the website, with a way to report what belongs to somebody else.
- Done: a copy from a store downloads only from the user's own servers, never from a TV service or a playlist (`Downs.may` in `apps/lectusplay/lib/loads.dart`).
- Done: a list with seven free films for the people who check, `site/sample.m3u`.
- Done: the updates the app finds by itself are off in the copies for both stores.
