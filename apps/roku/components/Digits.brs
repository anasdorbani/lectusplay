' So many digits: a PIN, or the code that lets this Roku in.
' args: {title, text, many, sort: "pin" | "code", pin: {salt, hash}, give}; for a right PIN the page under it hears `give`.

sub init()
    m.title = words(m.top, "", 260, 300, 760, 60, true)
    m.text = story(m.top, "", 260, 384, 700, 30, 3)
    m.show = mk("Group", m.top, { "translation": [260, 520] })
    m.said = words(m.top, "", 260, 640, 760, 30, true)
    m.said.color = "0xA37BF5FF"
    m.keys = mk("Keys", m.top, { "translation": [1180, 330], "sort": "digits" })
    m.keys.observeField("press", "onKey")
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.typed = ""
    m.busy = false
end sub

sub focus()
    m.keys.setFocus(true)
end sub

sub begin()
    a = m.top.args
    m.title.text = a.title
    m.text.text = txt(a.text)
    lay()
end sub

sub lay()
    empty(m.show)
    a = m.top.args
    for n = 0 to a.many - 1
        mk("Poster", m.show, { "translation": [n * 92, 0], "uri": "pkg:/images/key.9.png", "width": 78, "height": 92, "blendColor": "0x1C1A24FF" })
        if n < len(m.typed) then
            if a.sort = "pin" then
                mk("Poster", m.show, { "translation": [n * 92 + 28, 35], "uri": "pkg:/images/circle.png", "width": 22, "height": 22 })
            else
                l = words(m.show, mid(m.typed, n + 1, 1), n * 92, 0, 78, 44, true)
                l.height = 92
                l.horizAlign = "center"
                l.vertAlign = "center"
            end if
        end if
    end for
end sub

sub onKey(e as Object)
    k = e.getData()
    if m.busy then return
    m.said.text = ""
    a = m.top.args
    if k = "erase" then m.typed = left(m.typed, len(m.typed) - 1) else m.typed = m.typed + k
    lay()
    if len(m.typed) < a.many then return
    m.busy = true
    m.said.text = "One moment"
    if a.sort = "code" then
        ask("POST", "/v1/join", { "code": m.typed, "device": m.global.device }, "onJoined")
    else
        m.slow = createObject("roSGNode", "Slow")
        m.slow.want = { "pin": a.pin, "typed": m.typed }
        m.slow.observeField("done", "onRight")
        m.slow.control = "RUN"
    end if
end sub

sub wrong(text as String)
    m.busy = false
    m.typed = ""
    m.said.text = text
    lay()
end sub

sub onJoined(e as Object)
    a = e.getData()
    if good(a) then
        m.top.go = { "act": "joined", "token": a.data.token }
    else if a.code = 0 then
        wrong("Home does not answer. Is it switched on?")
    else
        wrong("This code does not fit, or it is too old.")
    end if
end sub

sub onRight(e as Object)
    if yes(e.getData().right) then m.top.told = mapOf(m.top.args.give) else wrong("This PIN does not fit.")
end sub
