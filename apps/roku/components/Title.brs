' The page of a movie, a show or an episode. args: {item, play}; with `play` a show begins where it was.

sub init()
    m.back = mk("Poster", m.top, { "translation": [640, 0], "width": 1280, "height": 720, "loadDisplayMode": "scaleToZoom", "opacity": 0.85 })
    m.fade = picture(m.top, "pkg:/images/fade.png", 640, 0, 1280, 720)
    m.all = mk("Group", m.top, {})
    m.words = mk("LayoutGroup", m.all, { "translation": [120, 560], "vertAlignment": "bottom", "itemSpacings": [16] })
    m.name = words(m.words, "", 0, 0, 1250, 68, true)
    m.name.wrap = true
    m.name.maxLines = 2
    m.part = words(m.words, "", 0, 0, 1250, 36, true)
    m.facts = mk("LayoutGroup", m.words, { "layoutDirection": "horiz", "vertAlignment": "center", "itemSpacings": [14, 8] })
    m.fact = words(m.facts, "", 0, 0, 0, 30, false)
    m.star = icon(m.facts, "star_full", 0, 0, 26)
    m.star.blendColor = "0xA37BF5FF"
    m.mark = words(m.facts, "", 0, 0, 0, 30, true)
    m.about = story(m.words, "", 0, 0, 1100, 30, 5)
    m.buttons = mk("Buttons", m.all, { "translation": [120, 604] })
    m.buttons.observeField("press", "onPress")
    m.rows = rowList(m.all, 120, 730, 1800)
    m.rows.observeField("rowItemFocused", "onLit")
    m.rows.observeField("rowItemSelected", "onPick")
    m.soon = timer(0.35, false, "choose")
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.top.observeField("again", "load")
    m.top.observeField("closed", "onClosed")
    m.low = false
    m.ready = false
    m.over = false
    m.season = ""
    m.round = 0
end sub

sub onClosed()
    m.over = true
end sub

sub focus()
    if m.low then m.rows.setFocus(true) else m.buttons.setFocus(true)
    if m.ready then load()
end sub

sub begin()
    m.i = m.top.args.item
    m.play = yes(m.top.args.play)
    m.seasons = []
    m.episodes = []
    m.like = []
    m.extras = []
    m.coming = invalid
    head()
    load()
end sub

' ---- what Home says: the title, then what goes with it

sub load()
    m.round = m.round + 1
    ask("GET", media("/Items/" + m.i.Id), invalid, "onItem", { "round": m.round })
end sub

sub onItem(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if m.over or t.round <> m.round then return
    if not good(a) then
        if a.code = 401 then return
        m.about.text = wordsFor(a)
        m.ready = true
        return
    end if
    m.i = a.data
    m.waits = 1
    id = m.i.Id
    ask("GET", media("/Items/" + id + "/Similar", ["limit", 16]), invalid, "onPart", { "round": m.round, "what": "like" })
    if m.i.Type = "Series" then
        m.waits = 3
        ask("GET", media("/Shows/" + id + "/Seasons"), invalid, "onPart", { "round": m.round, "what": "seasons" })
        ask("GET", media("/Shows/NextUp", ["seriesId", id, "enableResumable", "true", "limit", 1]), invalid, "onPart", { "round": m.round, "what": "coming" })
    end if
    if num(m.i.LocalTrailerCount) > 0 then
        m.waits = m.waits + 1
        ask("GET", media("/Items/" + id + "/LocalTrailers"), invalid, "onPart", { "round": m.round, "what": "trailers" })
    end if
    if num(m.i.SpecialFeatureCount) > 0 then
        m.waits = m.waits + 1
        ask("GET", media("/Items/" + id + "/SpecialFeatures"), invalid, "onPart", { "round": m.round, "what": "features" })
    end if
    m.trailers = []
    m.features = []
end sub

sub onPart(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if m.over or t.round <> m.round then return
    l = []
    if good(a) then l = itemsOf(a)
    if t.what = "coming" then
        m.coming = invalid
        if l.count() > 0 then m.coming = l[0]
    else
        m[t.what] = l
    end if
    m.waits = m.waits - 1
    if m.waits > 0 then return
    if m.i.Type <> "Series" or m.seasons.count() = 0 then
        draw()
        return
    end if
    want = m.season
    if want = "" and m.coming <> invalid then want = txt(m.coming.SeasonId)
    m.season = m.seasons[0].Id
    for each s in m.seasons
        if s.Id = want then m.season = s.Id
    end for
    askEpisodes(true)
end sub

sub askEpisodes(whole as Boolean)
    ask("GET", media("/Shows/" + m.i.Id + "/Episodes", ["seasonId", m.season, "fields", "Overview"]), invalid, "onEpisodes", { "season": m.season, "whole": whole })
end sub

sub onEpisodes(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if m.over or t.season <> m.season then return
    if good(a) then m.episodes = itemsOf(a) else m.episodes = []
    ' Nothing was begun yet: the first one.
    if m.coming = invalid and m.episodes.count() > 0 then m.coming = m.episodes[0]
    if t.whole or m.rows.content = invalid then
        draw()
        return
    end if
    row = m.rows.content.getChild(1)
    empty(row)
    for each x in m.episodes
        row.appendChild(episodeCard(x))
    end for
end sub

' ---- what is shown

sub head()
    i = m.i
    m.name.text = nameOf(i)
    m.part.text = ""
    if i.Type = "Episode" then m.part.text = txt(i.Name)
    m.fact.text = factsOf(i)
    m.star.visible = num(i.CommunityRating) > 0
    m.mark.text = ""
    if m.star.visible then m.mark.text = (int(i.CommunityRating * 10 + 0.5) / 10).toStr()
    m.about.text = txt(i.Overview)
    m.back.uri = backdropOf(i, 1280)
    l = []
    if i.Type = "Series" then
        if m.coming <> invalid then
            text = "Play "
            if reached(m.coming) > 0 then text = "Continue "
            l.push({ "id": "play", "icon": "play", "text": text + numberOf(m.coming), "say": true })
        end if
    else
        text = "Play"
        if reached(i) > 0 then text = "Continue, " + lasting(most(60, longOf(i) - reached(i))) + " left"
        l.push({ "id": "play", "icon": "play", "text": text, "say": true })
        if reached(i) > 0 then l.push({ "id": "first", "icon": "restart", "text": "From the start" })
    end if
    if m.extras.count() > 0 and num(i.LocalTrailerCount) > 0 then l.push({ "id": "trailer", "icon": "trailer", "text": "Trailer" })
    if i.Type = "Episode" and txt(i.SeriesId) <> "" then l.push({ "id": "show", "icon": "shows", "text": "All episodes" })
    u = mapOf(i.UserData)
    text = "My list"
    if yes(u.IsFavorite) then text = "In my list"
    sign = "heart"
    if yes(u.IsFavorite) then sign = "heart_full"
    l.push({ "id": "heart", "icon": sign, "text": text, "on": yes(u.IsFavorite) })
    text = "Not seen"
    if yes(u.Played) then text = "Seen"
    l.push({ "id": "seen", "icon": "check", "text": text, "on": yes(u.Played) })
    m.buttons.list = l
end sub

function episodeCard(x as Object) as Object
    name = txt(x.Name)
    if x.IndexNumber <> invalid then name = said(x.IndexNumber) + ". " + name
    under = dayOf(txt(x.PremiereDate))
    if longOf(x) > 0 then under = joined([under, lasting(longOf(x))], ", ")
    return stillCard(x, name, under)
end function

sub draw()
    m.extras = []
    m.extras.append(m.trailers)
    m.extras.append(m.features)
    head()
    l = []
    jump = [0, 0]
    first = 0
    if m.seasons.count() > 0 then
        cards = []
        for each s in m.seasons
            c = createObject("roSGNode", "Card")
            c.sort = "word"
            c.named = txt(s.Name)
            c.picked = (s.Id = m.season)
            c.item = s
            if c.picked then jump = [0, cards.count()]
            cards.push(c)
        end for
        l.push({ "title": "", "high": 84, "size": [220, 60], "cards": cards })
        cards = []
        for n = 0 to m.episodes.count() - 1
            cards.push(episodeCard(m.episodes[n]))
            if m.coming <> invalid then
                if m.episodes[n].Id = m.coming.Id then first = n
            end if
        end for
        l.push({ "title": "", "high": 320, "size": [372, 293], "cards": cards })
    end if
    cards = []
    for each p in listOf(m.i.People)
        if cards.count() < 20 then
            c = createObject("roSGNode", "Card")
            c.sort = "cast"
            c.named = txt(p.Name)
            c.under = txt(p.Role)
            if c.under = "" then c.under = txt(p.Type)
            if txt(p.PrimaryImageTag) <> "" then c.pic = imageOf(p.Id, "Primary", p.PrimaryImageTag, 200)
            cards.push(c)
        end if
    end for
    if cards.count() > 0 then l.push({ "title": "Cast", "high": 404, "size": [150, 309], "cards": cards })
    cards = []
    for each x in m.extras
        under = ""
        if longOf(x) > 0 then under = lasting(longOf(x))
        cards.push(stillCard(x, txt(x.Name), under))
    end for
    if cards.count() > 0 then l.push({ "title": "Trailer and extras", "high": 380, "size": [372, 293], "cards": cards })
    cards = []
    for each x in m.like
        cards.push(posterCard(x))
    end for
    if cards.count() > 0 then l.push({ "title": "More like this", "high": 392, "size": [200, 300], "cards": cards })
    was = m.rows.rowItemFocused
    had = m.rows.content <> invalid
    if l.count() = 0 then
        m.rows.content = invalid
        if m.low then sink(false)
    else
        fillRows(m.rows, l)
        if had and m.low and was <> invalid then
            if was.count() = 2 then
                if was[0] < l.count() then
                    if was[1] < l[was[0]].cards.count() then jump = was
                end if
            end if
        end if
        ' The episodes stand at the one that comes next, also before somebody goes there.
        if first > 0 and jump[0] = 0 then m.rows.jumpToRowItem = [1, first]
        m.rows.jumpToRowItem = jump
    end if
    m.ready = true
    if m.play then
        m.play = false
        if m.coming <> invalid then start(m.coming, -1)
    end if
end sub

' The rows come up when the highlight goes into them.
sub sink(down as Boolean)
    m.low = down
    if down then
        m.all.translation = [0, -660]
        m.back.opacity = 0.25
    else
        m.all.translation = [0, 0]
        m.back.opacity = 0.85
    end if
    m.words.visible = not down
    if down then m.rows.setFocus(true) else m.buttons.setFocus(true)
end sub

' ---- choosing

sub onLit()
    c = litCard(m.rows)
    if c = invalid or not m.low then return
    if c.sort = "word" then
        if c.item.Id <> m.season then m.soon.control = "start"
    end if
end sub

' Another season, once the highlight rests on it.
sub choose()
    c = litCard(m.rows)
    if c = invalid then return
    if c.sort <> "word" then return
    if c.item.Id = m.season then return
    m.season = c.item.Id
    row = m.rows.content.getChild(0)
    for n = 0 to row.getChildCount() - 1
        o = row.getChild(n)
        ' A card draws itself anew only when it is another one.
        k = createObject("roSGNode", "Card")
        k.sort = "word"
        k.named = o.named
        k.item = o.item
        k.picked = (o.item.Id = m.season)
        if k.picked <> o.picked then row.replaceChild(k, n)
    end for
    askEpisodes(false)
end sub

sub onPick()
    c = pickedCard(m.rows)
    if c = invalid then return
    if c.sort = "word" then
        choose()
    else if c.sort = "still" then
        if c.item.Type = "Episode" then start(c.item, -1) else start(c.item, 0)
    else if c.sort = "poster" then
        m.top.go = { "open": "Title", "args": { "item": c.item } }
    end if
end sub

' `from` -1 is where it was.
sub start(i as Object, from as Integer)
    m.top.go = { "open": "Player", "args": { "item": i, "from": from } }
end sub

sub onPress(e as Object)
    id = e.getData()
    if id = "play" then
        if m.i.Type = "Series" then start(m.coming, -1) else start(m.i, -1)
    else if id = "first" then
        start(m.i, 0)
    else if id = "trailer" then
        start(m.extras[0], 0)
    else if id = "show" then
        m.top.go = { "open": "Title", "args": { "item": { "Id": m.i.SeriesId, "Type": "Series", "Name": txt(m.i.SeriesName) } } }
    else if id = "heart" then
        change("/UserFavoriteItems/", "IsFavorite")
    else if id = "seen" then
        change("/UserPlayedItems/", "Played")
    end if
end sub

' At once here, and then at Home.
sub change(path as String, what as String)
    i = m.i
    u = mapOf(i.UserData)
    on = not yes(u[what])
    u[what] = on
    i.UserData = u
    m.i = i
    head()
    how = "DELETE"
    if on then how = "POST"
    ask(how, media(path + m.i.Id), invalid, "onChanged")
end sub

sub onChanged(e as Object)
    if not good(e.getData()) then m.top.go = { "act": "note", "text": "That did not work" }
    if not m.over then load()
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press then return false
    if key = "down" and not m.low and m.rows.content <> invalid then
        sink(true)
        return true
    end if
    if (key = "up" or key = "back") and m.low then
        sink(false)
        return true
    end if
    if key = "play" then
        c = litCard(m.rows)
        if m.low and c <> invalid then
            if c.sort = "still" then
                start(c.item, -1)
                return true
            end if
        end if
        if m.i.Type <> "Series" then
            start(m.i, -1)
        else if m.coming <> invalid then
            start(m.coming, -1)
        end if
        return true
    end if
    ' An episode has a page of its own, with its story.
    if key = "options" and m.low then
        c = litCard(m.rows)
        if c <> invalid then
            if c.sort = "still" and c.item.Type = "Episode" then
                m.top.go = { "open": "Title", "args": { "item": c.item } }
                return true
            end if
        end if
    end if
    return false
end function
