# Design rules

For everything drawn in this app. They come from the owner's wishes and from the TV guides of Google, Amazon and Netflix.

1. **Icon first.** If people know the icon (search, settings, play, subtitles, sound, speed, episodes, save, more), show only the icon. Its name appears only while it is highlighted. Words stay where no icon says it: titles, languages, groups, and the one main action (Play).
2. **One line, not a paragraph.** No sentence that explains what the screen already shows. A help line appears once, for a few seconds, then never again.
3. **The picture is the design.** Artwork, posters and channel marks fill the screen, left and right. No boxes around everything, no rows of equal pills, no decoration. Films and shows are always upright posters without words on them; only channels, episodes and web pages are wide. A name on a picture lies in a soft fade without an edge, never on a solid bar; how far something is, is a thin round line inside the card. Live TV has three levels from left to right: groups, channels, programmes. Up and down stays in a level, left always goes one level back, and time only moves inside the programmes. Streaming services (Netflix, HBO Max, Disney+) are the one row of marks: a wide tile in the colour of the brand with its logo, under Continue in Shows and Movies. One exception: among new episodes a show's poster says which one came and when ("S2 E9  today"), in the soft dark lower edge, and the large words above name the episode with its dates. Every episode card says how long it is and when it was first shown.
4. **One menu.** A narrow strip of icons at the left. The logo above them is a filled shape with the play sign cut out of it, in the same quiet colour as the icons. It opens with names when the highlight enters it, over the page. At most six main places on top, the rest below.
5. **Choices open when asked.** Filters, sorting, categories and options are behind one icon and slide in. In the player, episodes, channels and similar titles rise from the bottom, under the picture. What is chosen now is shown next to the title.
6. **Two presses.** Anything common is at most two presses from where people are. Left always reaches the menu, Back always goes one step up.
7. **The highlight is never lost.** Always one, always clearly visible, never jumping. Coming back lands where you left.
8. **State is always visible.** Loading, problems, recording and live are shown by a mark that does not move things around. While something loads, quiet grey shapes stand where the pictures and words will be, and one soft light passes over all of them from left to right; what arrives fades in over them. Shapes appear only after 0.12 s, so what is there at once never flickers.
9. **Readable from the sofa.** Nothing under 24 px on the 1920 canvas, strong contrast over any picture, nothing important in the outer 5 %.
10. **Quick.** A key press shows a result at once. Movement only by position and opacity, 150 to 250 ms. Two things take longer because nobody waits for them: the light behind a page (750 ms) and the opening (2.5 s, any key ends it; white on the purple of the app's tile, whatever colour is chosen). What depends only on the list (services, kinds, newest) is worked out once when an update ends and kept in a file; opening a page only draws.
11. **Every remote key does the sensible thing.** Play plays what is highlighted, Menu shows its options, rewind and fast forward jump along it.
12. **Black, and lit by what is highlighted.** Every page is true black, never grey. The highlighted film, show or channel lights the page from the upper right with a soft blur of its own picture, and the light changes slowly as the highlight moves. The menu at the left stays dark so its icons are always clear. Settings, search and other pages without artwork stay black.
13. **One colour.** White words, and one theme colour (purple unless changed) for what is highlighted, chosen or playing. Resting buttons are quiet glass that goes with any picture. Green, amber and red only for done, now and problems. Colours come from `Ui`, never written in a page.
- **Dots for state.** Where several of the same kind are checked, each has a dot: orange while it is asked, green when it works, red when it does not. Words stand beside it, since not everybody can tell the colours apart.
- **A new version** is said once, on Home, never over a film, and Later means a day of quiet.

## The player

One player on every device, calm: it belongs to the picture. The TV's measures are the first ones, on the 1920 canvas.

- **What it is**, at the lower left above the line: the poster (200 x 300; for an episode its own still, for a channel its logo), the name in large words, one line of facts with a yellow star and the rating, and two lines of the story. For an episode the facts are season, episode, length and date; for a channel its name and the times of the programme. All of it comes from what the lists and the title's page already know. A story that arrives later fades in, in a place kept free for it: nothing else moves. On a small phone the same head stands at the top.
- **The clock and when it ends**, at the top right of a TV.
- **Pause and play is one plain white sign** in the middle, without a round or a word. Two bars close into the triangle in 150 ms. It shows while everything shows, on pause, and for a moment on play. Laptops, tablets and phones have back 10, forward 10, previous and next beside it.
- **A thin line** (8 px on the TV, 4 px elsewhere): played in the theme's colour, loaded a little lighter, a white knob. Under it the time at the left and the icons at the right, always in this order: previous, next, versions, audio, subtitles, episodes or channels or more like this, more. A channel also has go live, when it is behind, and record.
- **Names only where an icon needs one.** The name stands over the icon while it is highlighted, or after 350 ms under the pointer. Never on pause, play, previous, next, back 10, forward 10, back, full screen or close.
- **White is the highlight here**: a white round behind the dark icon, a white row in lists and panels. The theme's colour is only on the line.
- **No boxes.** Darkness lies only where words are. Questions are words on the picture; the one that will happen by itself fills up. Numbers of the network are in More, and on the picture only while the connection is too slow.
- **Keys of the TV.** OK pauses and shows everything, with the highlight on the line; OK again plays and it fades. Left and Right move in time, also while nothing shows; then only the line comes. Taps add up, a held key goes faster and lands when it is let go, Back before that stays. Down goes to the icons, Up to the episodes, channels or similar titles, and Down puts those away. Back hides, then leaves.
- **Paused for a while**: the line and the icons go; the poster, the name, the story and what is left stay.

## Moving pictures

Video on a page has no box. It lies behind the page, its edges melt into black (`Veil`), and it only ever moves or grows; it is never cut or started again. While it is on its way, the channel's sign breathes in its place, in the channel's colour. What moves takes 340 ms with one curve, `Veil.EASE`; a highlight glides in 150 ms.
