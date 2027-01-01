' Looking for LectusPlay Home, at the start and when it is somewhere else.

sub init()
    picture(m.top, "pkg:/images/logo.png", 715, 250, 490, 96)
    m.title = words(m.top, "", 260, 440, 1400, 52, true)
    m.title.horizAlign = "center"
    m.text = story(m.top, "", 360, 520, 1200, 32, 3)
    m.text.horizAlign = "center"
    m.spin = mk("BusySpinner", m.top, { "translation": [928, 660], "visible": false })
    m.spin.poster.uri = "pkg:/images/icons/sync.png"
    m.spin.poster.width = 64
    m.spin.poster.height = 64
    m.buttons = mk("Buttons", m.top, { "translation": [0, 680] })
    m.buttons.observeField("press", "onPress")
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.homes = []
end sub

sub focus()
    if m.buttons.visible then m.buttons.setFocus(true) else m.top.setFocus(true)
end sub

sub begin()
    if yes(m.top.args.look) then
        look(kept("at"), true)
    else
        show(txt(m.top.args.say), "Is it switched on?", [{ "id": "look", "icon": "sync", "text": "Look again", "say": true }, { "id": "type", "text": "Type its address", "say": true }])
    end if
end sub

sub look(at as String, scan as Boolean)
    m.title.text = "Looking for your Home"
    m.text.text = ""
    m.buttons.visible = false
    m.spin.visible = true
    m.spin.control = "start"
    m.at = at
    m.finder = createObject("roSGNode", "Finder")
    m.finder.want = { "at": at, "token": kept("token"), "home": kept("home"), "scan": scan }
    m.finder.observeField("found", "onFound")
    m.finder.control = "RUN"
    focus()
end sub

sub show(title as String, text as String, l as Object)
    m.spin.visible = false
    m.spin.control = "stop"
    m.title.text = title
    m.text.text = text
    m.buttons.list = l
    m.buttons.translation = [int((1920 - m.buttons.wide) / 2), 680]
    m.buttons.visible = true
    focus()
    ' Now that one of them is lit it may be wider.
    m.buttons.translation = [int((1920 - m.buttons.wide) / 2), 680]
end sub

sub onFound(e as Object)
    f = e.getData()
    l = [{ "id": "look", "icon": "sync", "text": "Look again", "say": true }, { "id": "type", "text": "Type its address", "say": true }]
    if f.state = "proven" then
        m.top.go = { "act": "proven", "home": f.homes[0] }
    else if f.state = "open" then
        m.homes = f.homes
        if f.homes.count() = 1 then
            m.top.go = { "act": "join", "home": f.homes[0] }
            return
        end if
        l = []
        for n = 0 to least(3, f.homes.count() - 1)
            l.push({ "id": n.toStr(), "icon": "home", "text": f.homes[n].name + ", " + f.homes[n].at, "say": true })
        end for
        show("Which Home is yours?", "", l)
    else if f.state = "stranger" then
        l.push({ "id": "new", "text": "Join another Home", "say": true })
        show("This is another Home", "At " + m.at + " is not the Home that this Roku joined.", l)
    else if kept("token") <> "" then
        l.push({ "id": "new", "text": "Join another Home", "say": true })
        show("Home does not answer", "Is it switched on, and is this Roku in the same network?", l)
    else
        show("No Home found", "LectusPlay Home runs on a computer in your house. Is it switched on, and is this Roku in the same network?", l)
    end if
end sub

sub onPress(e as Object)
    id = e.getData()
    if id = "look" then
        look(kept("at"), true)
    else if id = "type" then
        m.dialog = typing("Where is your Home?", kept("typed"), false, "Connect", "onTyped")
    else if id = "new" then
        m.top.go = { "act": "out" }
    else
        m.top.go = { "act": "join", "home": m.homes[id.toInt()] }
    end if
end sub

sub onTyped(e as Object)
    t = m.dialog.text.trim()
    shutDialog()
    if e.getData() <> 0 or t = "" then return
    keep("typed", t)
    look(t, false)
end sub
