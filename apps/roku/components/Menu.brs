' The places of the app, at the left: icons, with words while it is open.

sub init()
    m.at = 1
    m.back = mk("Rectangle", m.top, { "width": 110, "height": 1080, "color": "0x000000CC" })
    picture(m.top, "pkg:/images/mark.png", 30, 48, 50, 40)
    m.box = mk("Group", m.top, {})
    build()
end sub

sub build()
    empty(m.box)
    m.l = []
    add("search", "search", "Search")
    add("home", "home", "Home")
    if m.top.live then add("live", "live", "Live TV")
    add("films", "film", "Movies")
    add("shows", "shows", "Shows")
    add("yours", "heart", "My list")
    add("who", "person", "Who is watching")
    add("settings", "gear", "Settings")
    light()
end sub

sub add(id as String, sign as String, text as String)
    y = 150 + m.l.count() * 84
    if id = "who" then y = 870
    if id = "settings" then y = 954
    g = mk("Group", m.box, { "translation": [18, y] })
    back = mk("Poster", g, { "uri": "pkg:/images/pill.9.png", "width": 74, "height": 72, "blendColor": "0x7C3AEDFF" })
    i = icon(g, sign, 20, 19, 34)
    l = words(g, text, 78, 0, 250, 28, true)
    l.height = 72
    l.vertAlign = "center"
    m.l.push({ "id": id, "back": back, "icon": i, "words": l })
end sub

sub light()
    if m.l = invalid then return
    for n = 0 to m.l.count() - 1
        o = m.l[n]
        lit = m.top.on and n = m.at
        o.words.visible = m.top.on
        o.back.visible = lit
        if m.top.on then o.back.width = 340 else o.back.width = 74
        if o.id = m.top.here and not lit then o.icon.blendColor = "0xA37BF5FF" else o.icon.blendColor = "0xFFFFFFFF"
    end for
end sub

sub turn()
    if m.top.on then
        m.back.width = 380
        m.back.color = "0x0B0A0FFA"
        for n = 0 to m.l.count() - 1
            if m.l[n].id = m.top.here then m.at = n
        end for
        m.top.setFocus(true)
    else
        m.back.width = 110
        m.back.color = "0x000000CC"
    end if
    light()
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press or not m.top.on then return false
    if key = "up" then
        if m.at > 0 then m.at = m.at - 1
        light()
    else if key = "down" then
        if m.at < m.l.count() - 1 then m.at = m.at + 1
        light()
    else if key = "OK" then
        m.top.pick = m.l[m.at].id
    else if key = "right" then
        m.top.close = true
    else
        return key = "left"
    end if
    return true
end function
