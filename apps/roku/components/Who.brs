' Who is watching: the faces of everybody here.

sub init()
    t = words(m.top, "Who is watching?", 0, 150, 1920, 60, true)
    t.horizAlign = "center"
    m.faces = mk("Group", m.top, { "translation": [0, 320] })
    m.top.focusable = true
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.top.observeField("heard", "onHeard")
    m.at = 0
    m.l = []
end sub

sub focus()
    m.top.setFocus(true)
end sub

sub begin()
    empty(m.faces)
    m.l = []
    people = m.top.args.people
    last = kept("who")
    for n = 0 to people.count() - 1
        w = people[n]
        y = int(n / 5)
        many = least(5, people.count() - y * 5)
        g = mk("Group", m.faces, { "translation": [960 - many * 145 + (n mod 5) * 290, y * 320] })
        back = mk("Poster", g, { "translation": [41, -9], "uri": "pkg:/images/circle.png", "width": 208, "height": 208, "blendColor": "0xA37BF5FF" })
        mk("Poster", g, { "translation": [47, -3], "uri": "pkg:/images/circle.png", "width": 196, "height": 196, "blendColor": "0x000000FF" })
        picture(g, faceOf(w), 52, 2, 186, 186)
        t = words(g, w.name, 10, 214, 270, 30, true)
        t.horizAlign = "center"
        if w.pin <> invalid then icon(g, "lock", 133, 256, 24)
        m.l.push({ "who": w, "back": back })
        if w.who = last then m.at = n
    end for
    light()
end sub

sub light()
    for n = 0 to m.l.count() - 1
        m.l[n].back.visible = (n = m.at)
    end for
    ' More than two rows of people: the one under the highlight is always there.
    m.faces.translation = [0, 320 - 320 * int(most(0, int(m.at / 5) - 1))]
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press or m.l.count() = 0 then return false
    if key = "OK" then
        w = m.l[m.at].who
        if w.pin = invalid then
            m.top.go = { "act": "watch", "person": w }
        else
            m.top.go = { "open": "Digits", "args": { "title": w.name, "text": "PIN", "many": 4, "sort": "pin", "pin": w.pin, "give": w } }
        end if
        return true
    end if
    to_ = m.at
    if key = "left" then to_ = m.at - 1
    if key = "right" then to_ = m.at + 1
    if key = "up" then to_ = m.at - 5
    if key = "down" then to_ = m.at + 5
    if key = "down" and to_ >= m.l.count() and int(m.at / 5) < int((m.l.count() - 1) / 5) then to_ = m.l.count() - 1
    if to_ = m.at then return false
    if to_ >= 0 and to_ < m.l.count() then m.at = to_
    light()
    return true
end function

' The PIN was right.
sub onHeard()
    m.top.go = { "act": "watch", "person": m.top.heard }
end sub
