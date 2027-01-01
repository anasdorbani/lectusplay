' The app: which page is open, who is watching, and what it does at the start.

sub init()
    m.top.backgroundUri = ""
    m.top.backgroundColor = "0x000000FF"
    m.top.palette = mk("RSGPalette", invalid, { "colors": { "DialogBackgroundColor": "0x1C1A24FF", "DialogItemColor": "0xFFFFFFFF", "DialogTextColor": "0xFFFFFFFF", "DialogFocusColor": "0x7C3AEDFF", "DialogFocusItemColor": "0xFFFFFFFF", "DialogSecondaryTextColor": "0xCFC9DBFF", "DialogSecondaryItemColor": "0xA37BF540", "DialogInputFieldColor": "0x2A2733FF", "DialogKeyboardColor": "0x2A2733FF", "DialogFootprintColor": "0x7C3AED80" } })
    id = kept("id")
    if id = "" then
        id = left(createObject("roDeviceInfo").getRandomUUID().replace("-", ""), 16)
        keep("id", id)
    end if
    name = createObject("roDeviceInfo").getFriendlyName()
    if name = "" then name = "Roku"
    m.line = createObject("roSGNode", "Line")
    m.global.addFields({ "line": m.line, "base": "", "address": "", "token": "", "homeId": "", "homeName": "", "logins": false, "who": "0", "person": {}, "people": [], "device": { "id": id, "name": left(name, 40), "kind": "tv" }, "plays": false, "signedIn": "" })
    m.stack = []
    m.pages = mk("Group", m.top, {})
    m.menu = mk("Menu", m.top, { "visible": false })
    m.menu.observeField("pick", "onMenu")
    m.menu.observeField("close", "shutMenu")
    m.note = mk("Group", m.top, { "visible": false })
    m.noteBack = mk("Poster", m.note, { "uri": "pkg:/images/pill.9.png", "height": 72, "blendColor": "0x2A2733FF" })
    m.noteWords = words(m.note, "", 32, 0, 0, 28, true)
    m.noteWords.height = 72
    m.noteWords.vertAlign = "center"
    m.noteTimer = timer(5, false, "hideNote")
    m.beat = timer(10, true, "askTime")
    m.again = timer(2, false, "listen")
    m.later = timer(4, false, "people")
    m.told5 = false
    m.rev = 0
    m.library = 0
    m.global.observeField("plays", "askTime")
    m.line.observeField("gone", "onGone")
    m.line.observeField("ready", "begin")
    m.line.control = "RUN"
end sub

sub begin()
    m.line.unobserveField("ready")
    reset("Find", { "look": true })
end sub

' ---- pages

sub open(name as String, args as Object)
    p = createObject("roSGNode", name)
    p.observeField("go", "onGo")
    p.observeField("told", "onTold")
    n = m.stack.count()
    if n > 0 and not p.above then m.stack[n - 1].visible = false
    m.stack.push(p)
    m.pages.appendChild(p)
    p.args = args
    dress()
    p.shown = true
end sub

sub reset(name as String, args as Object)
    while m.stack.count() > 0
        drop()
    end while
    open(name, args)
end sub

sub drop()
    p = m.stack.pop()
    p.closed = true
    p.unobserveField("go")
    p.unobserveField("told")
    m.pages.removeChild(p)
end sub

' One page up.
sub up()
    drop()
    p = m.stack[m.stack.count() - 1]
    p.visible = true
    dress()
    p.shown = true
end sub

sub dress()
    p = m.stack[m.stack.count() - 1]
    m.menu.on = false
    m.menu.visible = p.menu
    for n = m.stack.count() - 1 to 0 step -1
        if m.stack[n].place <> "" then
            m.menu.here = m.stack[n].place
            exit for
        end if
    end for
end sub

sub shutMenu()
    m.menu.on = false
    m.stack[m.stack.count() - 1].shown = true
end sub

sub onMenu()
    place(m.menu.pick)
end sub

sub place(where as String)
    if where = "search" then
        reset("Search", {})
    else if where = "live" then
        reset("Live", {})
    else if where = "who" then
        m.menu.on = false
        open("Who", { "people": m.global.people })
    else if where = "settings" then
        reset("Settings", {})
    else
        reset("Shelf", { "place": where })
    end if
end sub

' What pages ask for: {open, args} another page on top, {act} something for the whole app.
sub onGo(e as Object)
    g = e.getData()
    if g.open <> invalid then
        open(g.open, mapOf(g.args))
        return
    end if
    if g.act = "back" then
        if m.stack.count() > 1 then up()
    else if g.act = "join" then
        useHome(g.home)
        reset("Join", {})
    else if g.act = "proven" then
        useHome(g.home)
        m.global.token = kept("token")
        people()
    else if g.act = "joined" then
        m.global.token = g.token
        m.global.signedIn = txt(g.who)
        keep("token", g.token)
        keep("home", m.global.homeId)
        keep("at", m.global.address)
        people()
    else if g.act = "watch" then
        watch(g.person)
    else if g.act = "home" then
        place("home")
    else if g.act = "timeup" then
        timeUp()
    else if g.act = "more" then
        m.told5 = false
        ask("POST", "/v1/time?who=" + m.global.who, { "more": 30 }, "onMore")
    else if g.act = "out" then
        out()
    else if g.act = "find" then
        reset("Find", { "look": true })
    else if g.act = "note" then
        note(g.text)
    end if
end sub

' A page is done and says something to the one under it.
sub onTold(e as Object)
    w = e.getData()
    up()
    m.stack[m.stack.count() - 1].heard = w
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press or m.stack.count() = 0 then return false
    p = m.stack[m.stack.count() - 1]
    if key = "left" and p.menu and not m.menu.on then
        m.menu.on = true
        return true
    end if
    if key <> "back" then return false
    if m.menu.on and m.stack.count() > 1 then
        shutMenu()
        return true
    end if
    if m.stack.count() > 1 then
        up()
        return true
    end if
    if p.menu and p.place <> "home" then
        place("home")
        return true
    end if
    return false
end function

' ---- Home

sub useHome(h as Object)
    m.global.base = h.base
    m.global.address = h.at
    m.global.homeId = h.id
    m.global.homeName = h.name
    m.global.logins = h.logins
end sub

sub onGone()
    if m.global.token = "" then return
    out()
end sub

' This Roku is no longer one of the household.
sub out()
    m.global.token = ""
    m.global.signedIn = ""
    for each k in ["token", "home", "who"]
        keep(k, "")
    end for
    reset("Find", { "look": true })
end sub

' Everybody here and their PINs, which Home gives in parts.
sub people()
    m.all = {}
    m.pins = {}
    ask("POST", "/v1/sync", { "since": 0, "set": [] }, "onPeople", {}, 30000)
end sub

sub onPeople(e as Object)
    a = e.getData()
    if m.global.token = "" then return
    if not good(a) then
        if a.code = 401 then return
        reset("Find", { "say": "Home does not answer" })
        m.later.control = "start"
        return
    end if
    for each x in listOf(a.data.set)
        k = x.k.split("|")
        if k[0] = "person" then
            if x.v = invalid then m.all.delete(k[1]) else m.all[k[1]] = x.v
        else if k[0] = "pin" then
            if x.v = invalid then m.pins.delete(k[1]) else m.pins[k[1]] = x.v
        end if
    end for
    m.rev = a.data.rev
    if yes(a.data.more) then
        ask("POST", "/v1/sync", { "since": a.data.rev, "set": [] }, "onPeople", {}, 30000)
        return
    end if
    l = []
    for each who in m.all
        v = m.all[who]
        l.push({ "who": who, "name": txt(v.name), "face": txt(v.face), "color": txt(v.color), "admin": yes(v.admin), "pin": m.pins[who], "order": who.toInt() })
    end for
    l.sortBy("order")
    m.global.people = l
    ' Who just signed in with a password needs no PIN.
    for each w in l
        if w.who = m.global.signedIn then
            watch(w)
            return
        end if
    end for
    if l.count() = 0 then
        watch({ "who": "0", "name": "" })
    else if l.count() = 1 and l[0].pin = invalid then
        watch(l[0])
    else
        reset("Who", { "people": l })
    end if
end sub

sub watch(w as Object)
    m.global.who = w.who
    m.global.person = w
    keep("who", w.who)
    m.menu.live = false
    m.told5 = false
    place("home")
    ask("GET", live(""), invalid, "onLive", { "who": w.who }, 120000)
    m.beat.control = "start"
    askTime()
    if m.waits = invalid then listen()
end sub

sub onLive(e as Object)
    a = e.getData()
    if good(a) and e.getRoSGNode().tag.who = m.global.who then m.menu.live = num(a.data["count"]) > 0
end sub

' Hears when films came or went.
sub listen()
    if m.global.token = "" then
        m.waits = invalid
        return
    end if
    m.waits = ask("GET", "/v1/wait?since=" + said(m.rev) + "&library=" + said(m.library), invalid, "onNews", {}, 90000)
end sub

sub onNews(e as Object)
    a = e.getData()
    m.again.duration = 10
    if good(a) then
        m.again.duration = 2
        news = m.library <> 0 and num(a.data.library) <> m.library
        if num(a.data.rev) <> m.rev then ask("GET", live(""), invalid, "onLive", { "who": m.global.who }, 120000)
        m.library = num(a.data.library)
        m.rev = num(a.data.rev)
        if news and m.stack.count() > 0 then m.stack[m.stack.count() - 1].again = true
    end if
    m.again.control = "start"
end sub

' ---- the minutes of the day: Home counts them, this says whether something plays (docs/home.md, "Channels ready made")

sub askTime()
    if m.global.token = "" then return
    ask("POST", "/v1/time?who=" + m.global.who, { "plays": m.global.plays }, "onTime", { "who": m.global.who })
end sub

sub onTime(e as Object)
    a = e.getData()
    if not good(a) or e.getRoSGNode().tag.who <> m.global.who then return
    if a.data.left = invalid or not m.global.plays then return
    n = a.data.left
    if n > 300 then
        m.told5 = false
    else if n <= 0 then
        timeUp()
    else if not m.told5 then
        m.told5 = true
        k = int((n + 59) / 60)
        if k = 1 then note("1 minute left") else note(k.toStr() + " minutes left")
    end if
end sub

sub timeUp()
    place("home")
    open("TimeUp", {})
end sub

sub onMore(e as Object)
    if good(e.getData()) then place("home") else note("That did not work")
end sub

sub note(text as String)
    m.noteWords.text = text
    wide = wideOf(m.noteWords) + 64
    m.noteBack.width = wide
    m.note.translation = [int((1920 - wide) / 2), 70]
    m.note.visible = true
    m.noteTimer.control = "start"
end sub

sub hideNote()
    m.note.visible = false
end sub
