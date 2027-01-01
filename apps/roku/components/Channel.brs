' A channel on the whole screen. Home fetches it from its service and gives it in pieces, by a ticket (docs/home.md, "Other screens").
' args: {group, at, many, channel}.

sub init()
    m.video = mk("Video", m.top, { "width": 1920, "height": 1080, "enableUI": false, "enableTrickPlay": false })
    m.video.observeField("state", "onState")
    m.info = mk("Group", m.top, {})
    picture(m.info, "pkg:/images/shade.png", 0, 0, 1920, 1080)
    m.sign = mk("Poster", m.info, { "translation": [90, 62], "width": 150, "height": 98, "loadDisplayMode": "scaleToFit" })
    m.name = words(m.info, "", 270, 134, 1100, 30, false)
    m.name.color = "0xCFC9DBFF"
    m.now = words(m.info, "", 270, 66, 1100, 52, true)
    m.when = words(m.info, "", 1430, 76, 400, 30, true)
    m.when.horizAlign = "right"
    m.after = words(m.info, "", 90, 930, 1700, 28, false)
    m.after.color = "0xB8B2C6FF"
    mk("Rectangle", m.info, { "translation": [90, 984], "width": 1740, "height": 6, "color": "0xFFFFFF40" })
    m.part = mk("Rectangle", m.info, { "translation": [90, 984], "width": 0, "height": 6, "color": "0xA37BF5FF" })
    m.say = words(m.top, "", 260, 500, 1400, 40, true)
    m.say.horizAlign = "center"
    m.spin = mk("BusySpinner", m.top, { "translation": [928, 508], "visible": false })
    m.spin.poster.uri = "pkg:/images/icons/sync.png"
    m.spin.poster.width = 64
    m.spin.poster.height = 64
    m.soon = timer(0.35, false, "begin")
    m.rest = timer(5, false, "hide")
    m.beat = timer(1, true, "tick")
    m.top.focusable = true
    m.top.observeField("args", "start")
    m.top.observeField("shown", "focus")
    m.top.observeField("closed", "onClosed")
    m.ticket = ""
    m.turn = 0
    m.tries = 0
    m.ending = false
    m.over = false
    m.list = {}
    m.asked = {}
end sub

sub focus()
    m.top.setFocus(true)
end sub

sub onClosed()
    shut()
    m.over = true
    m.beat.control = "stop"
end sub

sub start()
    a = m.top.args
    m.list[a.at.toStr()] = a.channel
    m.beat.control = "start"
    go(a.at)
end sub

' Another channel: its name at once, its picture once no more keys come.
sub go(n as Integer)
    count = m.top.args.many
    m.at = (n + count) mod count
    m.tries = 0
    m.good = 0
    m.heard = false
    m.say.text = ""
    shut()
    m.spin.visible = true
    m.spin.control = "start"
    ' The ones beside it, for the next key.
    from = int(m.at / 60) * 60
    for each k in [from, from - 60, from + 60]
        if k >= 0 and k < count and abs(m.at - k) < 75 and m.asked[k.toStr()] = invalid then
            m.asked[k.toStr()] = nowSeconds()
            ask("GET", live("/channels", ["group", m.top.args.group, "from", k, "most", 60]), invalid, "onPart", { "from": k }, 120000)
        end if
    end for
    show()
    m.soon.duration = 0.35
    m.soon.control = "start"
end sub

sub onPart(e as Object)
    a = e.getData()
    k = e.getRoSGNode().tag.from
    if m.over then return
    if not good(a) then
        m.asked.delete(k.toStr())
        return
    end if
    l = listOf(a.data.channels)
    for n = 0 to l.count() - 1
        m.list[(k + n).toStr()] = l[n]
    end for
    draw()
end sub

function here() as Dynamic
    return m.list[m.at.toStr()]
end function

' ---- playing

sub begin()
    if m.over then return
    c = here()
    ' A service with one screen gives nothing new before the last one is given back.
    if c = invalid or m.ending then
        m.soon.duration = 0.3
        m.soon.control = "start"
        return
    end if
    k = instr(1, c.id, ":0:")
    m.turn = m.turn + 1
    body = { "own": true, "who": m.global.who, "items": [{ "sid": left(c.id, k - 1), "kind": 0, "id": mid(c.id, k + 3) }], "profile": profileOf(2), "mimes": ["application/vnd.apple.mpegurl"], "stream": false }
    ask("POST", "/v1/tickets", body, "onTicket", { "turn": m.turn }, 40000)
end sub

sub onTicket(e as Object)
    a = e.getData()
    stale = m.over or e.getRoSGNode().tag.turn <> m.turn
    if good(a) then
        path = a.data.items[0].url
        id = path.split("/s/")[1].split("/")[0]
        if stale then
            ask("DELETE", "/v1/tickets/" + id, invalid, "")
            return
        end if
        m.ticket = id
        m.good = nowSeconds()
        c = createObject("roSGNode", "ContentNode")
        c.url = m.global.base + path
        c.streamFormat = "hls"
        c.live = true
        c.title = here().name
        m.video.content = c
        m.video.control = "play"
        return
    end if
    if stale or a.code = 401 then return
    if a.why = "time" then
        m.top.go = { "act": "timeup" }
    else if a.code = 403 and a.why = "limit" then
        oops("This channel is not for you")
    else if a.code = 403 then
        oops("Live TV does not play away from home by this address")
    else if a.code = 503 and a.why = "ffmpeg" then
        oops("Home cannot give channels to a TV yet. Its converter is missing.")
    else
        again()
    end if
end sub

sub shut()
    m.turn = m.turn + 1
    m.soon.control = "stop"
    m.global.plays = false
    if m.ticket = "" then return
    m.video.control = "stop"
    m.ending = true
    ask("DELETE", "/v1/tickets/" + m.ticket, invalid, "onEnded")
    ask("POST", "/v1/playing", {}, "")
    m.ticket = ""
end sub

sub onEnded()
    m.ending = false
end sub

' Cut off: once more, a little later each time.
sub again()
    if m.over then return
    shut()
    m.tries = m.tries + 1
    if m.tries > 4 then
        oops("This channel does not answer now")
        return
    end if
    m.spin.visible = true
    m.soon.duration = m.tries * m.tries
    m.soon.control = "start"
end sub

sub oops(text as String)
    m.spin.visible = false
    m.spin.control = "stop"
    m.say.text = text
end sub

sub onState()
    s = m.video.state
    if m.ticket = "" then return
    m.global.plays = (s = "playing")
    if s = "playing" then
        m.spin.visible = false
        m.tries = 0
    else if s = "buffering" then
        m.spin.visible = true
    else if s = "error" or s = "finished" then
        again()
    end if
end sub

sub tick()
    if m.over then return
    if m.info.visible then draw()
    if m.ticket = "" then return
    now = nowSeconds()
    if m.video.state = "playing" then
        m.good = now
        if m.begun = invalid then m.begun = now
    else
        m.begun = invalid
        if now - m.good > 25 then again()
        return
    end if
    c = here()
    ' Somebody really watches it: the last channel, and for who looks after Home.
    if not m.heard and now - m.begun > 8 then
        m.heard = true
        m.beats = 0
        ask("POST", live("/last"), { "id": c.id }, "")
    end if
    if m.heard then
        if m.beats mod 30 = 0 then
            on = ""
            if c.now <> invalid then on = txt(c.now.name)
            ask("POST", "/v1/playing", { "name": c.name, "sub": on, "live": true, "at": 0, "length": 0, "paused": false, "way": "direct", "who": m.global.who }, "")
        end if
        m.beats = m.beats + 1
    end if
    ' What was on is over.
    if c.now <> invalid then
        k = int(m.at / 60) * 60
        if c.now.stop / 1000# < now and now - num(m.asked[k.toStr()]) > 60 then
            m.asked[k.toStr()] = now
            ask("GET", live("/channels", ["group", m.top.args.group, "from", k, "most", 60]), invalid, "onPart", { "from": k }, 120000)
        end if
    end if
end sub

' ---- what is shown

sub draw()
    c = here()
    if c = invalid then return
    name = c.name
    if num(c.number) > 0 then name = said(c.number) + "  " + name
    m.name.text = name
    uri = ""
    if txt(c.picture) <> "" then uri = m.global.base + c.picture + "?ApiKey=" + m.global.token
    if m.sign.uri <> uri then m.sign.uri = uri
    m.now.text = c.name
    m.when.text = ""
    m.part.width = 0
    if c.now <> invalid then
        m.now.text = txt(c.now.name)
        m.when.text = hour(c.now.start) + " to " + hour(c.now.stop)
        m.part.width = 1740 * most(0, least(1, (nowSeconds() - c.now.start / 1000#) / most(1, (c.now.stop - c.now.start) / 1000#)))
    end if
    m.after.text = ""
    if c["next"] <> invalid then m.after.text = "Live. Next, " + hour(c["next"].start) + ": " + txt(c["next"].name)
end sub

sub show()
    m.info.visible = true
    draw()
    m.rest.control = "start"
end sub

sub hide()
    m.info.visible = false
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press then return false
    if key = "up" then
        go(m.at - 1)
    else if key = "down" then
        go(m.at + 1)
    else if key = "OK" then
        if m.say.text <> "" then
            go(m.at)
        else if m.info.visible then
            hide()
        else
            show()
        end if
    else if key = "back" and m.info.visible and m.say.text = "" then
        hide()
    else
        return key <> "back"
    end if
    return true
end function
