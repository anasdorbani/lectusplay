' Home, Movies, Shows and My list: what is highlighted in words with its picture behind, and rows of posters below.

sub init()
    m.top.menu = true
    m.back = mk("Poster", m.top, { "translation": [640, 0], "width": 1280, "height": 720, "loadDisplayMode": "scaleToZoom", "opacity": 0.85 })
    picture(m.top, "pkg:/images/fade.png", 640, 0, 1280, 720)
    ' The words stand on the rows, however many they are.
    m.words = mk("LayoutGroup", m.top, { "translation": [160, 492], "vertAlignment": "bottom", "itemSpacings": [14] })
    m.name = words(m.words, "", 0, 0, 1150, 60, true)
    m.part = words(m.words, "", 0, 0, 1150, 34, true)
    m.facts = mk("LayoutGroup", m.words, { "layoutDirection": "horiz", "vertAlignment": "center", "itemSpacings": [14, 8] })
    m.fact = words(m.facts, "", 0, 0, 0, 28, false)
    m.star = icon(m.facts, "star_full", 0, 0, 26)
    m.star.blendColor = "0xA37BF5FF"
    m.mark = words(m.facts, "", 0, 0, 0, 28, true)
    m.about = story(m.words, "", 0, 0, 1000, 28, 3)
    m.rows = rowList(m.top, 160, 528, 1760)
    m.rows.numRows = 2
    m.rows.observeField("rowItemFocused", "onLit")
    m.rows.observeField("rowItemSelected", "onPick")
    m.say = story(m.top, "", 160, 300, 1100, 34, 3)
    m.slow = timer(0.25, false, "light")
    m.later = timer(5, false, "load")
    m.round = 0
    m.ready = false
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.top.observeField("again", "load")
    m.top.observeField("closed", "onClosed")
end sub

sub onClosed()
    m.round = -1
    m.later.control = "stop"
end sub

sub focus()
    m.rows.setFocus(true)
    ' Back from a movie: the place in it has changed.
    if m.ready then load()
end sub

sub begin()
    m.top.place = m.top.args.place
    load()
end sub

' The rows of each place: a name, and where it comes from.
function wanted() as Object
    place = m.top.place
    fields = "Overview,Genres,ChildCount"
    l = []
    if place = "yours" then return l
    kinds = { "home": "Movie,Video,Episode", "films": "Movie,Video", "shows": "Episode" }
    l.push({ "title": "Continue", "path": media("/UserItems/Resume", ["includeItemTypes", kinds[place], "limit", 20, "fields", fields]) })
    if place <> "films" then l.push({ "title": "Next episodes", "path": media("/Shows/NextUp", ["limit", 20, "enableResumable", "false", "fields", fields]) })
    if place = "home" then
        l.push({ "title": "New movies", "path": media("/Items/Latest", ["includeItemTypes", "Movie", "limit", 30, "groupItems", "true", "fields", fields]) })
        l.push({ "title": "New shows", "path": media("/Items/Latest", ["includeItemTypes", "Series", "limit", 30, "groupItems", "true", "fields", fields]) })
        l.push({ "title": "My list", "path": media("/Items", ["isFavorite", "true", "includeItemTypes", "Movie,Video,Series", "recursive", "true", "limit", 30, "fields", fields]) })
    else if place = "films" then
        l.push({ "title": "New", "path": media("/Items/Latest", ["includeItemTypes", "Movie", "limit", 30, "groupItems", "true", "fields", fields]) })
    else
        l.push({ "title": "New", "path": media("/Items/Latest", ["includeItemTypes", "Series", "limit", 30, "groupItems", "true", "fields", fields]) })
    end if
    return l
end function

' All movies or all shows, 64 at a time.
function partOf(from as Integer) as String
    kind = "Movie,Video"
    if m.top.place = "shows" then kind = "Series"
    more = ["includeItemTypes", kind, "recursive", "true", "sortBy", "SortName", "startIndex", from, "limit", 64, "fields", "Overview,Genres,ChildCount"]
    if m.top.place = "yours" then
        more[1] = "Movie,Video,Series"
        more.append(["isFavorite", "true"])
    end if
    return media("/Items", more)
end function

sub load()
    m.round = m.round + 1
    m.lists = wanted()
    m.all = []
    m.total = 0
    m.asking = false
    m.failed = invalid
    m.waits = m.lists.count()
    for n = 0 to m.lists.count() - 1
        ask("GET", m.lists[n].path, invalid, "onList", { "n": n, "round": m.round })
    end for
    if m.top.place <> "home" then
        m.waits = m.waits + 1
        ask("GET", partOf(0), invalid, "onAll", { "round": m.round })
    end if
end sub

sub onList(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if t.round <> m.round then return
    if good(a) then m.lists[t.n].items = itemsOf(a) else m.failed = a
    came()
end sub

sub onAll(e as Object)
    a = e.getData()
    if e.getRoSGNode().tag.round <> m.round then return
    if good(a) then
        m.all = itemsOf(a)
        m.total = num(a.data.TotalRecordCount)
    else
        m.failed = a
    end if
    came()
end sub

sub came()
    m.waits = m.waits - 1
    if m.waits > 0 then return
    l = []
    for each x in m.lists
        cards = []
        for each i in listOf(x.items)
            cards.push(posterCard(i))
        end for
        if cards.count() > 0 then l.push({ "title": x.title, "high": 392, "size": [200, 300], "cards": cards })
    end for
    cards = []
    for each i in m.all
        cards.push(posterCard(i))
    end for
    titles = { "films": "All movies", "shows": "All shows", "yours": "My list" }
    l.append(gridRows(cards, 8, txt(titles[m.top.place])))
    m.loaded = cards.count()
    if l.count() = 0 then
        tell(invalid)
        if m.failed <> invalid then
            if m.failed.code = 401 then return
            m.say.text = wordsFor(m.failed)
            m.later.control = "start"
        else if m.top.place = "yours" then
            m.say.text = "Nothing here yet. The heart on a title puts it here."
        else if m.top.place = "home" then
            m.say.text = "Your movies and shows appear here. Add a folder in Home, on a phone or a computer."
        else if m.top.place = "films" then
            m.say.text = "No movies yet. Add a folder in Home, on a phone or a computer."
        else
            m.say.text = "No shows yet. Add a folder in Home, on a phone or a computer."
        end if
        m.rows.content = invalid
        m.ready = true
        return
    end if
    m.say.text = ""
    was = m.rows.rowItemFocused
    fillRows(m.rows, l)
    if m.ready and was <> invalid then
        if was.count() = 2 and was[0] < l.count() then
            if was[1] < l[was[0]].cards.count() then m.rows.jumpToRowItem = was
        end if
    end if
    m.ready = true
    m.slow.control = "start"
end sub

sub onLit()
    m.slow.control = "start"
    if m.rows.content = invalid or m.asking or m.loaded >= m.total then return
    if m.rows.rowItemFocused[0] < m.rows.content.getChildCount() - 3 then return
    m.asking = true
    ask("GET", partOf(m.loaded), invalid, "onMore", { "round": m.round })
end sub

sub onMore(e as Object)
    a = e.getData()
    if e.getRoSGNode().tag.round <> m.round then return
    m.asking = false
    if not good(a) then return
    cards = []
    for each i in itemsOf(a)
        cards.push(posterCard(i))
    end for
    if cards.count() = 0 then m.total = m.loaded
    m.loaded = m.loaded + cards.count()
    moreRows(m.rows, cards, 8)
end sub

sub light()
    c = litCard(m.rows)
    if c <> invalid then tell(c.item)
end sub

sub tell(i as Dynamic)
    m.words.visible = (i <> invalid)
    if i = invalid then
        m.back.uri = ""
        return
    end if
    m.name.text = nameOf(i)
    m.part.text = ""
    if i.Type = "Episode" then m.part.text = txt(i.Name)
    m.fact.text = factsOf(i)
    m.star.visible = num(i.CommunityRating) > 0
    m.mark.text = ""
    if m.star.visible then m.mark.text = (int(i.CommunityRating * 10 + 0.5) / 10).toStr()
    m.about.text = txt(i.Overview)
    m.back.uri = backdropOf(i, 1280)
end sub

sub onPick()
    c = pickedCard(m.rows)
    if c <> invalid then m.top.go = { "open": "Title", "args": { "item": c.item } }
end sub

' The play key begins at once, without the page of the title.
function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press then return false
    if key = "play" then
        c = litCard(m.rows)
        if c = invalid then return false
        if c.item.Type = "Series" then
            m.top.go = { "open": "Title", "args": { "item": c.item, "play": true } }
        else
            m.top.go = { "open": "Player", "args": { "item": c.item } }
        end if
        return true
    end if
    ' Back goes to the first row before it leaves.
    if key = "back" and m.rows.content <> invalid then
        at = m.rows.rowItemFocused
        if at.count() = 2 then
            if at[0] > 0 then
                m.rows.jumpToRowItem = [0, 0]
                return true
            end if
        end if
    end if
    return false
end function
