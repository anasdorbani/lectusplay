' Coming in: another device lets this Roku in, or somebody signs in with a name and a password.

sub init()
    m.card = mk("Poster", m.top, { "translation": [250, 300], "uri": "pkg:/images/pill.9.png", "width": 480, "height": 480, "visible": false })
    m.code = mk("Group", m.card, {})
    m.title = words(m.top, "", 820, 300, 1000, 60, true)
    m.text = story(m.top, "", 820, 386, 940, 32, 3)
    m.match = words(m.top, "", 820, 500, 200, 96, true)
    m.hint = words(m.top, "This number shows there too", 980, 545, 700, 30, false)
    m.hint.color = "0xB8B2C6FF"
    m.hint.visible = false
    m.buttons = mk("Buttons", m.top, { "translation": [820, 690] })
    m.buttons.observeField("press", "onPress")
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.top.observeField("closed", "onClosed")
    m.later = timer(4, false, "begin")
    m.over = false
    m.round = 0
end sub

sub onClosed()
    m.over = true
    m.later.control = "stop"
end sub

sub focus()
    m.buttons.setFocus(true)
end sub

sub begin()
    if m.over then return
    l = [{ "id": "code", "text": "Type a code", "say": true }]
    if m.global.logins then l.push({ "id": "name", "icon": "person", "text": "Name and password", "say": true })
    l.push({ "id": "find", "text": "Another Home", "say": true })
    m.buttons.list = l
    m.round = m.round + 1
    ask("POST", "/v1/ask", { "device": m.global.device }, "onAsked")
end sub

sub say(title as String, text as String)
    m.card.visible = false
    m.match.text = ""
    m.hint.visible = false
    m.title.text = title
    m.text.text = text
end sub

sub onAsked(e as Object)
    a = e.getData()
    if m.over then return
    if good(a) then
        m.title.text = "Scan with your phone"
        m.text.text = "Or press Let it in on any device where LectusPlay is open."
        m.match.text = txt(a.data.match)
        m.hint.visible = true
        at = txt(a.data.at)
        if at = "" then at = m.global.address
        if left(at, 4) <> "http" then at = "http://" + at
        ask("POST", "/web/qr", at + "/a#" + a.data.ask, "onSquares")
        hear(a.data.ask, a.data.secret)
        return
    end if
    m.later.duration = 4
    if a.code = 409 then
        ' The first one here makes the account of the admin, which nobody wants to do with a remote.
        say("This Home is new", "Open " + m.global.address + " on a phone or a computer first.")
    else if a.code = 403 then
        ' Away from home nobody is asked; a code and a password always work.
        say("Come in", "Type the code that a device of yours shows under Your devices, Add a device.")
        return
    else if a.code = 429 then
        m.later.duration = 15
        say("One moment", "")
    else
        say("Home does not answer", "Is it switched on?")
    end if
    m.later.control = "start"
end sub

' The code to scan, as Home drew it: one letter for each square, "1" is dark.
sub onSquares(e as Object)
    a = e.getData()
    if m.over or not good(a) then return
    s = a.text.replace(chr(34), "")
    n = int(sqr(len(s)) + 0.5)
    if n < 21 or n * n <> len(s) then return
    empty(m.code)
    one = int(420 / n)
    edge = int((480 - one * n) / 2)
    for y = 0 to n - 1
        row = mid(s, y * n + 1, n)
        x = 0
        while x < n
            if mid(row, x + 1, 1) = "1" then
                k = x
                while k < n and mid(row, k + 1, 1) = "1"
                    k = k + 1
                end while
                mk("Rectangle", m.code, { "translation": [edge + x * one, edge + y * one], "width": (k - x) * one, "height": one, "color": "0x1B0B33FF" })
                x = k
            else
                x = x + 1
            end if
        end while
    end for
    m.card.visible = true
end sub

sub hear(id as String, secret as String)
    ask("GET", "/v1/ask/" + id + "?secret=" + secret, invalid, "onHeard", { "id": id, "secret": secret, "round": m.round }, 40000)
end sub

sub onHeard(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if m.over or t.round <> m.round then return
    if not good(a) then
        m.later.control = "start"
        return
    end if
    state = txt(a.data.state)
    if state = "wait" then
        hear(t.id, t.secret)
    else if state = "yes" then
        m.top.go = { "act": "joined", "token": a.data.token }
    else if state = "no" then
        say("Not let in", "")
        m.later.control = "start"
    else
        begin()
    end if
end sub

sub onPress(e as Object)
    id = e.getData()
    if id = "code" then
        m.top.go = { "open": "Digits", "args": { "title": "Type a code", "text": "It is on a device that is in: Your devices, Add a device", "many": 6, "sort": "code" } }
    else if id = "name" then
        m.dialog = typing("Your name", "", false, "Next", "onName")
    else
        m.top.go = { "act": "find" }
    end if
end sub

' ---- with a name and a password

sub onName(e as Object)
    m.name = m.dialog.text.trim()
    ' The next window takes the place of this one.
    if e.getData() = 0 and m.name <> "" then
        m.dialog = typing("Password of " + m.name, "", true, "Sign in", "onPassword")
    else
        shutDialog()
    end if
end sub

sub onPassword(e as Object)
    m.password = m.dialog.text
    picked = e.getData()
    shutDialog()
    if picked <> 0 or m.password = "" then return
    ' Whoever lets this Roku in meanwhile is not heard any more.
    m.round = m.round + 1
    m.later.control = "stop"
    say("One moment", "Your password is checked. This can take a little.")
    ask("POST", "/v1/login", { "name": m.name }, "onNonce")
end sub

sub onNonce(e as Object)
    a = e.getData()
    if m.over then return
    if not good(a) then
        refused(a)
        return
    end if
    m.nonce = a.data.nonce
    m.slow = createObject("roSGNode", "Slow")
    m.slow.want = { "password": m.password, "salt": a.data.salt, "rounds": a.data.rounds, "nonce": m.nonce, "device": m.global.device.id }
    m.slow.observeField("done", "onProof")
    m.slow.control = "RUN"
    m.password = ""
end sub

sub onProof(e as Object)
    ask("POST", "/v1/login/" + m.nonce, { "proof": e.getData().proof, "device": m.global.device }, "onSigned")
end sub

sub onSigned(e as Object)
    a = e.getData()
    if m.over then return
    if good(a) then
        m.top.go = { "act": "joined", "token": a.data.token, "who": txt(a.data.who) }
    else
        refused(a)
    end if
end sub

sub refused(a as Object)
    if a.code = 429 then
        say("Too many tries", "Wait a few minutes, then try again.")
    else if a.code = 403 then
        say("That did not fit", "Look at the name and the password, and try again.")
    else
        say("Home does not answer", "Is it switched on?")
    end if
    m.later.duration = 6
    m.later.control = "start"
end sub
