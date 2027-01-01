' Keys on the screen: letters for the search, or digits. `press` tells which: "a", "7", "space", "erase".

sub init()
    m.x = 0
    m.y = 0
    m.top.focusable = true
    m.top.observeField("focusedChild", "light")
end sub

sub build()
    empty(m.top)
    m.rows = []
    l = ["abcdef", "ghijkl", "mnopqr", "stuvwx", "yz0123", "456789"]
    extra = ["space", "erase"]
    if m.top.sort = "digits" then
        l = ["123", "456", "789", "0"]
        extra = ["erase"]
    end if
    for y = 0 to l.count() - 1
        r = []
        for x = 1 to len(l[y])
            r.push(keyAt(mid(l[y], x, 1), (x - 1) * 88, y * 88, 80))
        end for
        m.rows.push(r)
    end for
    if m.top.sort = "digits" then
        m.rows[3].push(keyAt("erase", 88, 264, 168))
    else
        m.rows.push([keyAt("space", 0, 528, 256), keyAt("erase", 264, 528, 256)])
    end if
    light()
end sub

function keyAt(name as String, x as Integer, y as Integer, wide as Integer) as Object
    g = mk("Group", m.top, { "translation": [x, y] })
    back = mk("Poster", g, { "uri": "pkg:/images/key.9.png", "width": wide, "height": 80 })
    if len(name) > 1 then
        icon(g, name, int(wide / 2) - 18, 22, 36)
    else
        l = words(g, name, 0, 0, wide, 34, true)
        l.height = 80
        l.horizAlign = "center"
        l.vertAlign = "center"
    end if
    return { "name": name, "back": back, "x": x, "wide": wide }
end function

sub light()
    if m.rows = invalid then return
    has = m.top.isInFocusChain()
    for y = 0 to m.rows.count() - 1
        for x = 0 to m.rows[y].count() - 1
            if has and x = m.x and y = m.y then m.rows[y][x].back.blendColor = "0x7C3AEDFF" else m.rows[y][x].back.blendColor = "0x1C1A24FF"
        end for
    end for
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press or m.rows = invalid then return false
    if key = "OK" then
        m.top.press = m.rows[m.y][m.x].name
        return true
    else if key = "left" and m.x > 0 then
        m.x = m.x - 1
    else if key = "right" and m.x < m.rows[m.y].count() - 1 then
        m.x = m.x + 1
    else if key = "up" and m.y > 0 then
        go(m.y - 1)
    else if key = "down" and m.y < m.rows.count() - 1 then
        go(m.y + 1)
    else
        return false
    end if
    light()
    return true
end function

' To the key above or below, whatever its width.
sub go(y as Integer)
    k = m.rows[m.y][m.x]
    center = k.x + k.wide / 2
    m.y = y
    m.x = m.rows[y].count() - 1
    for n = 0 to m.rows[y].count() - 1
        o = m.rows[y][n]
        if center < o.x + o.wide + 8 then
            m.x = n
            return
        end if
    end for
end sub
