' Round buttons with an icon. The one under the highlight says in words what it does; those with `say` always do.
' With `spread` they stand in three groups over so many dots, as on every large screen: each has a `side`, and its words stand under it.
' `list` is [{id, icon, text, say, on}], `press` tells the id.

sub init()
    m.at = 0
    m.top.focusable = true
    m.top.observeField("focusedChild", "lay")
end sub

sub build()
    was = ""
    if m.l <> invalid then
        if m.at < m.l.count() then was = m.l[m.at].id
    end if
    empty(m.top)
    m.l = []
    m.at = 0
    for each b in listOf(m.top.list)
        g = mk("Group", m.top, {})
        o = { "id": b.id, "g": g, "say": yes(b.say), "on": yes(b.on), "icon": invalid }
        o.back = mk("Poster", g, { "uri": "pkg:/images/pill.9.png", "height": 72 })
        room = 24
        if txt(b.icon) <> "" then
            o.icon = icon(g, b.icon, 19, 19, 34)
            room = 64
        end if
        o.words = words(g, txt(b.text), room, 0, 0, 28, true)
        o.words.height = 72
        o.words.vertAlign = "center"
        o.wide = room + wideOf(o.words) + 28
        o.side = txt(b.side)
        o.main = yes(b.main)
        if b.id = was or (was = "" and o.main) then m.at = m.l.count()
        m.l.push(o)
    end for
    lay()
end sub

sub lay()
    if m.l = invalid then return
    has = m.top.isInFocusChain()
    if m.top.spread > 0 then
        spread(has)
        return
    end if
    x = 0
    for n = 0 to m.l.count() - 1
        o = m.l[n]
        lit = has and n = m.at
        open = lit or o.say
        wide = 72
        if open then wide = o.wide
        o.g.translation = [x, 0]
        o.back.width = wide
        o.words.visible = open
        if lit then
            o.back.blendColor = "0x7C3AEDFF"
        else
            o.back.blendColor = "0x2A2733FF"
        end if
        if o.icon <> invalid then
            if o.on and not lit then o.icon.blendColor = "0xA37BF5FF" else o.icon.blendColor = "0xFFFFFFFF"
        end if
        x = x + wide + 16
    end for
    m.top.wide = x - 16
end sub

' What it is at the left, moving and playing in the middle, how it plays at the right.
sub spread(has as Boolean)
    for each side in ["left", "middle", "right"]
        all = 0
        for each o in m.l
            if o.side = side then all = all + widthOf(o) + 18
        end for
        all = all - 18
        x = 0
        if side = "middle" then x = int((m.top.spread - all) / 2)
        if side = "right" then x = m.top.spread - all
        for n = 0 to m.l.count() - 1
            o = m.l[n]
            if o.side = side then
                lit = has and n = m.at
                wide = widthOf(o)
                high = 72
                if o.main then high = 96
                o.g.translation = [x, int((96 - high) / 2)]
                o.back.width = wide
                o.back.height = high
                o.words.visible = lit or o.say
                if o.icon <> invalid then
                    o.icon.translation = [int((wide - 34) / 2), int((high - 34) / 2)]
                    o.words.translation = [int((wide - wideOf(o.words)) / 2), high + 2]
                    o.words.height = 40
                end if
                if lit then o.back.blendColor = "0x7C3AEDFF" else o.back.blendColor = "0xFFFFFF29"
                x = x + wide + 18
            end if
        end for
    end for
end sub

function widthOf(o as Object) as Integer
    if o.icon = invalid then return o.wide
    if o.main then return 96
    return 72
end function

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press or m.l = invalid then return false
    if key = "left" and m.at > 0 then
        m.at = m.at - 1
    else if key = "right" and m.at < m.l.count() - 1 then
        m.at = m.at + 1
    else if key = "OK" and m.at < m.l.count() then
        m.top.press = m.l[m.at].id
        return true
    else
        return false
    end if
    lay()
    return true
end function
