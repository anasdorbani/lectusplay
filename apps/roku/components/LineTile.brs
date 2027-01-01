' One line in a list: a channel with what is on, a group of channels, or something to choose.

sub draw()
    c = m.top.itemContent
    wide = int(m.top.width)
    high = int(m.top.height)
    if c = invalid or wide = 0 or high = 0 then return
    empty(m.top)
    m.back = mk("Poster", m.top, { "uri": "pkg:/images/key.9.png", "width": wide, "height": high, "blendColor": "0x7C3AEDFF" })
    x = 20
    room = wide - 40
    if c.sort = "channel" then
        l = words(m.top, c.low, 12, 0, 64, 24, false)
        l.height = high
        l.vertAlign = "center"
        l.horizAlign = "right"
        l.color = "0xCFC9DBFF"
        if c.pic <> "" then mk("Poster", m.top, { "translation": [92, 14], "width": 112, "height": high - 28, "loadDisplayMode": "scaleToFit", "uri": c.pic })
        x = 224
        room = wide - 244
        if c.picked then
            icon(m.top, "heart_full", wide - 46, int(high / 2) - 14, 28)
            room = room - 40
        end if
        words(m.top, c.named, x, 14, room, 28, true)
        l = words(m.top, c.under, x, 50, room, 24, false)
        l.color = "0xCFC9DBFF"
        if c.part > 0 then
            mk("Rectangle", m.top, { "translation": [x, high - 14], "width": room, "height": 4, "color": "0xFFFFFF33" })
            mk("Rectangle", m.top, { "translation": [x, high - 14], "width": int(room * least(1, c.part)), "height": 4, "color": "0xFFFFFFFF" })
        end if
    else
        if c.picked then room = room - 50
        l = words(m.top, c.named, x, 0, room, 28, c.picked)
        l.height = high
        l.vertAlign = "center"
        if c.picked then icon(m.top, "check", wide - 52, int(high / 2) - 15, 30)
    end if
    light()
end sub

sub light()
    if m.back = invalid then return
    if m.top.listHasFocus then m.back.opacity = m.top.focusPercent else m.back.opacity = 0
end sub
