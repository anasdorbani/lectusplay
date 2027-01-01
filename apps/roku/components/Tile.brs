' One card in a row: a poster, a wide picture with words under it, or only a word.

sub draw()
    c = m.top.itemContent
    wide = int(m.top.width)
    high = int(m.top.height)
    if c = invalid or wide = 0 or high = 0 then return
    empty(m.top)
    m.sort = c.sort
    if c.sort = "word" then
        m.ring = mk("Poster", m.top, { "uri": "pkg:/images/pill.9.png", "width": wide, "height": high, "blendColor": "0x7C3AEDFF" })
        l = words(m.top, c.named, 12, 0, wide - 24, 28, true)
        l.height = high
        l.horizAlign = "center"
        l.vertAlign = "center"
        if c.picked then mk("Rectangle", m.top, { "translation": [wide / 2 - 24, high - 6], "width": 48, "height": 4, "color": "0xA37BF5FF" })
        light()
        return
    end if
    tall = high
    if c.sort <> "poster" then tall = high - 84
    mk("Rectangle", m.top, { "width": wide, "height": tall, "color": "0x1C1A24FF" })
    if c.sort = "poster" or c.pic = "" then
        ' Seen as long as there is no picture.
        l = words(m.top, c.named, 14, 0, wide - 28, 26, true)
        l.height = tall
        l.wrap = true
        l.horizAlign = "center"
        l.vertAlign = "center"
        l.color = "0xB8B2C6FF"
    end if
    if c.pic <> "" then
        p = mk("Poster", m.top, { "width": wide, "height": tall, "loadDisplayMode": "scaleToZoom", "loadWidth": wide, "loadHeight": tall })
        p.uri = c.pic
    end if
    if c.low <> "" then
        picture(m.top, "pkg:/images/low.png", 0, tall - 90, wide, 90)
        words(m.top, c.low, 12, tall - 46, wide - 24, 24, true)
    end if
    if c.part > 0 then
        mk("Rectangle", m.top, { "translation": [0, tall - 6], "width": wide, "height": 6, "color": "0x000000AA" })
        mk("Rectangle", m.top, { "translation": [0, tall - 6], "width": int(wide * least(1, c.part)), "height": 6, "color": "0xA37BF5FF" })
    end if
    if c.seen then
        mk("Poster", m.top, { "translation": [wide - 46, 10], "width": 36, "height": 36, "uri": "pkg:/images/circle.png", "blendColor": "0x7C3AEDFF" })
        icon(m.top, "check", wide - 40, 16, 24)
    end if
    if c.sort <> "poster" then
        words(m.top, c.named, 2, tall + 10, wide - 4, 26, true)
        l = words(m.top, c.under, 2, tall + 44, wide - 4, 24, false)
        l.color = "0xB8B2C6FF"
    end if
    m.ring = mk("Poster", m.top, { "translation": [-7, -7], "uri": "pkg:/images/ring.9.png", "width": wide + 14, "height": tall + 14, "blendColor": "0xA37BF5FF" })
    light()
end sub

sub light()
    if m.ring = invalid then return
    if m.top.rowListHasFocus then m.ring.opacity = m.top.focusPercent * m.top.rowFocusPercent else m.ring.opacity = 0
end sub
