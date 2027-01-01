# Plug-ins

At the end a small program of your own, or one from somebody you trust, helps your LectusPlay Home. It can put a row of films on the Home screen, dim a lamp when a film starts, or fill in missing descriptions.

A plug-in runs beside LectusPlay Home, never inside it. It gets only what you allow.

## What you need

- [LectusPlay Home](home-setup.md) on a computer that stays on. You are its admin.
- A plug-in that runs, and its address, such as `http://192.168.1.40:9100`. Whoever made it says how to start it.

## Steps

1. Open Settings, **Home itself**, **Plug-ins**.
2. Choose **Add a plug-in**, type its address and press **Ask it**. Home asks what it is and what it wants.
3. Choose what it may do:
   - **Hear what happens**: what starts and stops, new titles, recordings.
   - **Know who it was**: the names of people and devices. This is off until you switch it on.
   - **Put rows on Home**: only with titles that you already have.
   - **Fill in what is missing**: descriptions, posters and ratings that Home did not find.
4. Press **Switch it on**.
5. Copy the secret and give it to the plug-in. With it the plug-in knows that your Home asks, and nobody else. It is shown only once.

## It worked when

The plug-in has a green dot. Its rows are on the Home screen after you open the app again.

## When it does not work

- **Nobody answers**: does the plug-in run? Open its address with `/plugin.json` at the end in a browser on the same computer as LectusPlay Home.
- **Paused**: it failed 10 times one after the other, so Home stopped asking it. Repair it, then press **Ask it again**.
- **The secret is lost**: open the plug-in and choose **New secret**.
- **No row**: none of its titles is in your library, or you may not see them.

## Limits

- A plug-in never gets your passwords, the login of your TV service, or the address of a stream.
- It cannot add films from elsewhere.
- It cannot bring subtitles yet.
- **Remove** takes away its rows and all it said about your titles.

Do you want to write one? [This is how](../plugins.md). There is a small example to begin with.
