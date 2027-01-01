' Round buttons with an icon. The one under the highlight says in words what it does; those with `say` always do.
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
        if b.id = was then m.at = m.l.count()
        m.l.push(o)
    end for
    lay()
end sub

sub lay()
    if m.l = invalid then return
    has = m.top.isInFocusChain()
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
