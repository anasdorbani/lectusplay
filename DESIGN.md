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

## The library, music and the rest

Drawn on the boards `New*` (`apps/design/new_*.py`). The same logic on every platform; nobody needs to know a technical word. Say movies, seen, Home, picture, smaller; never codec, transcode, match, metadata.

- **The menu's six places** are Search, Home, Live TV, Movies, Shows and Yours (the heart). Yours holds My list, Music, Photos, Books, Recordings, Downloads and History as large words on top, each only when something is in it, and opens where it was left. A main place with nothing in it goes away, and Music, then Photos, then Books moves up into it. Downloads are only on phones, tablets and computers. On a phone the chosen word stands first.
- **Settings have two groups**: Your home (for admins: Library, TV services, People, Your devices, Away from home, Home itself) and This device. What works by itself is no setting; rare things are behind More.
- **Library.** A folder is a row: icon of its kind, how many, faces of who sees it. Adding asks what is in it, then where it is. Looking through it is one line with a thin bar. A missing disk says "Not connected. Nothing is lost". Taking a folder out never touches files.
- **Unsure titles** come one by one: a picture out of the file, its name, up to one row of posters. One press decides and the next comes; None of these and Later stay. What a person changed says "Changed by you", with a way back, and is never overwritten.
- **A title's page**: the wide picture melts into black, its drawn name if there is one, one line of facts, Play, one pill for version and edition only when there are several, then cast in rounds, trailer and extras, its collection, more like this, and one quiet line about where the facts come from. A person's page shows only what is in this home. A collection is in the order of its story and plays the next unseen one.
- **Moving over**: the old server is found, people are matched by name, everything is ticked. It goes on when the page is closed; again makes nothing twice.
- **Lists in the player** lie at the right on soft darkness, the highlighted row white, everything else hidden meanwhile. The picture is Automatic; what needs more than the connection gives is orange, with one sentence why Home makes it smaller.
- **Downloads.** One button, four states: arrow, ring, on this device, waiting for Wi-Fi. The size (Best, Good, Small) is asked once. Of a show the next three are kept and seen ones go. Without a connection Home shows only what is here and says so once.
- **Recordings.** Record and Whole series stand side by side and ask nothing more. Too many at once is one sentence with the other time as the main button. When space ends, the oldest seen one goes first.
- **Moving in time** shows one picture above the place, with time and chapter; small gaps in the line are chapters.
- **Music.** Covers are square and bring the light. While music plays, one small bar stays at the bottom; a press opens the page with cover and words, where a press on a line goes there. On the TV only cover, light and words stay.
- **Photos** are by day, newest first, albums on top, uncut when opened. **Books** are upright; headphones on the cover mean it is read aloud. Its line is the chapter, not the book.
- **Away from home** says where it stands in one sentence and offers only the next step. An address of one's own is one row further and off at first.
- **Together** is a few faces at the top right of the player; who did what stands there for a moment. **Play on** is one list, whatever is behind it. A guest's link has an end, shows one title and can be taken back.
- **Home itself**: who watches now, the week as one plain chart, then rows. Every dot has a word beside it. Putting a copy back makes one of today first.
- **People**: any number, five in a row. Several may be admin, the last admin stays one.
- **Channels: a face or a house.** What only this person sees (hidden, own groups, order) carries their face; what counts for the whole home (name, guide, hours) carries the house, in two short lists, Only you and Everyone here; the second only admins see. Hold OK, a long press or the right button opens them. Hiding is done at once: the row says so and is itself Undo until one moves on. Hidden channels wait at the end of the groups and in Settings.
- **Own groups** stand before the service's, with a thin line between. A channel can be in several. Ordering is picking it up, moving and putting it down: OK on the TV, holding elsewhere.
- **A channel's guide** by hand: the likeliest first, each with what it says is on now, beside the running picture to compare. Hours move by half an hour, and the programmes move along at once.
- **A show's episodes** turn round with one icon, newest or oldest first; it is kept for this show and person.
- **Everything in depth.** Movie, show, season, episode, person, programme, album and book follow one order: name, one line, marks, story, the main button. Then, by going down: people, what people wrote, awards, a few facts. What is not known leaves no gap and no heading.
- **Marks** stand in one line, each as the logo of its source (or its name) and the number, never in two lines; what does not fit is behind the arrow, with the reviews. Each only when it really exists. In a list the logo stands once above the numbers.
- **How good the episodes are** is one row of dots for each season: the better, the larger and brighter, on a fixed scale and from one source; a small ring is still to come. Beside it stands one episode, the best so far or the highlighted one. A dot leads to the episode; where dots are too small to press, the row leads to the season. In lists the best has a small star.
- **An episode's page**: a press plays, as always; the page is behind the i, on the TV behind holding OK. The two beside it are always one press away.
- **Not seen yet**: of the story only the first sentence stays clear, the rest melts away until "Read all of it". Guests have no parts under their names, reviews wait, pictures are left out. An episode that is not in this home shows its guests with their parts.
- **Only its own words.** What is said of a show never stands in for one of its seasons or episodes: no story, picture or people is better than the wrong ones. A story that is word for word the show's counts as none.
- **A drawn name** is used only when it can stand on black: at least a quarter of the dots along its four edges are see-through (alpha below a tenth), and what is drawn is at least a quarter bright on average (0.299 red, 0.587 green, 0.114 blue). Otherwise the name is written.
- **Bars.** A picture with black bars left and right, about as wide as each other and each 4 to 30 of 100 of the width, is enlarged until they are gone.
- **Where it comes from**: each source once, the name with its licence when any of them says it.
- **The ring around words** keeps 6 to 10 away from them, and nothing grows or moves.
- **Awards**: a golden cup is won, a grey one was nominated. **A person's works**: white with a play sign is here, grey is not. **On a channel** a known movie or show has its poster, marks and people; Watch goes to the channel, From the start to the best place that has it.
