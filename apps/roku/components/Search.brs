' Search: keys at the left, what was found at the right, a moment after each letter.

sub init()
    m.top.menu = true
    m.top.place = "search"
    m.typed = ""
    icon(m.top, "search", 160, 76, 40)
    m.show = words(m.top, "", 216, 70, 470, 40, true)
    m.show.ellipsizeOnBoundary = false
    m.keys = mk("Keys", m.top, { "translation": [160, 170], "sort": "letters" })
    m.keys.observeField("press", "onKey")
    m.rows = rowList(m.top, 800, 76, 1120)
    m.rows.observeField("rowItemSelected", "onPick")
    m.rows.observeField("rowItemFocused", "onLit")
    m.say = story(m.top, "", 800, 90, 900, 34, 3)
    m.say.text = "Movies, shows and episodes"
    m.slow = timer(0.35, false, "look")
    m.top.observeField("shown", "focus")
    m.round = 0
    m.total = 0
    m.loaded = 0
    m.asking = false
    m.right = false
end sub

sub focus()
    if m.right then m.rows.setFocus(true) else m.keys.setFocus(true)
end sub

sub onKey(e as Object)
    k = e.getData()
    if k = "erase" then
        m.typed = left(m.typed, most(0, len(m.typed) - 1))
    else if k = "space" then
        if m.typed <> "" then m.typed = m.typed + " "
    else if len(m.typed) < 60 then
        m.typed = m.typed + k
    end if
    m.show.text = m.typed
    m.slow.control = "start"
end sub

function partOf(from as Integer) as String
    return media("/Items", ["searchTerm", m.typed.trim(), "includeItemTypes", "Movie,Video,Series,Episode", "recursive", "true", "startIndex", from, "limit", 60, "fields", "Overview,Genres,ChildCount"])
end function

sub look()
    ' Only what was typed last counts.
    m.round = m.round + 1
    if m.typed.trim() = "" then
        m.rows.content = invalid
        m.say.text = "Movies, shows and episodes"
        return
    end if
    ask("GET", partOf(0), invalid, "onFound", { "round": m.round, "from": 0 })
end sub

sub onFound(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if t.round <> m.round then return
    m.asking = false
    if not good(a) then
        if t.from = 0 then
            m.rows.content = invalid
            m.say.text = wordsFor(a)
        end if
        return
    end if
    cards = []
    for each i in itemsOf(a)
        cards.push(posterCard(i))
    end for
    m.total = num(a.data.TotalRecordCount)
    if cards.count() = 0 then m.total = m.loaded
    if t.from > 0 then
        m.loaded = m.loaded + cards.count()
        moreRows(m.rows, cards, 5)
        return
    end if
    m.loaded = cards.count()
    if cards.count() = 0 then
        m.rows.content = invalid
        m.say.text = "Nothing found"
        return
    end if
    m.say.text = ""
    fillRows(m.rows, gridRows(cards, 5, ""))
end sub

sub onLit()
    if m.rows.content = invalid or m.asking or m.loaded >= m.total then return
    if m.rows.rowItemFocused[0] < m.rows.content.getChildCount() - 3 then return
    m.asking = true
    ask("GET", partOf(m.loaded), invalid, "onFound", { "round": m.round, "from": m.loaded })
end sub

sub onPick()
    c = pickedCard(m.rows)
    if c <> invalid then m.top.go = { "open": "Title", "args": { "item": c.item } }
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press then return false
    if key = "right" and not m.right and m.rows.content <> invalid then
        m.right = true
        focus()
        return true
    end if
    if (key = "left" or key = "back") and m.right then
        m.right = false
        focus()
        return true
    end if
    return false
end function
