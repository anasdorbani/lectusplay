' The day is over for who watches: somebody else goes on, or the admin gives more.

sub init()
    m.face = picture(m.top, "", 855, 250, 210, 210)
    t = words(m.top, "That's it for today", 0, 520, 1920, 60, true)
    t.horizAlign = "center"
    m.buttons = mk("Buttons", m.top, { "translation": [700, 680] })
    m.buttons.observeField("press", "onPress")
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.top.observeField("heard", "onHeard")
end sub

sub focus()
    m.buttons.setFocus(true)
end sub

sub begin()
    m.face.uri = faceOf(m.global.person)
    l = [{ "id": "who", "icon": "person", "text": "Someone else", "say": true }]
    for each w in m.global.people
        if w.admin and w.pin <> invalid and m.admin = invalid then m.admin = w
    end for
    if m.admin <> invalid then
        ' On a device of their own nobody knows the PIN of somebody else: then its sum is only zeros.
        if m.admin.pin.hash.replace("0", "") <> "" then l.push({ "id": "more", "icon": "lock", "text": "30 minutes more", "say": true })
    end if
    m.buttons.list = l
    m.buttons.translation = [int((1920 - m.buttons.wide) / 2), 680]
end sub

sub onPress(e as Object)
    if e.getData() = "who" then
        m.top.go = { "open": "Who", "args": { "people": m.global.people } }
    else
        m.top.go = { "open": "Digits", "args": { "title": m.admin.name, "text": "It gives " + txt(m.global.person.name) + " 30 minutes more.", "many": 4, "sort": "pin", "pin": m.admin.pin, "give": { "more": true } } }
    end if
end sub

sub onHeard()
    m.top.go = { "act": "more" }
end sub
