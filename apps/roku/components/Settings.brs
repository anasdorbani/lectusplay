' What this Roku is joined to, and the way out.

sub init()
    m.top.menu = true
    m.top.place = "settings"
    words(m.top, "Settings", 160, 80, 1200, 60, true)
    m.y = 230
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
    m.buttons = mk("Buttons", m.top, { "translation": [160, 760] })
    m.buttons.list = [{ "id": "who", "icon": "person", "text": "Who is watching", "say": true }, { "id": "out", "icon": "out", "text": "Sign out", "say": true }]
    m.buttons.observeField("press", "onPress")
end sub

sub focus()
    m.buttons.setFocus(true)
end sub

sub begin()
    fact("Home", m.global.homeName)
    fact("Its address", m.global.address)
    fact("Who is watching", txt(m.global.person.name))
    fact("This Roku", m.global.device.name)
    fact("LectusPlay", createObject("roAppInfo").getVersion())
end sub

sub fact(name as String, value as String)
    if value = "" then return
    l = words(m.top, name, 160, m.y, 400, 32, false)
    l.color = "0xB8B2C6FF"
    words(m.top, value, 580, m.y, 1100, 32, true)
    m.y = m.y + 84
end sub

sub onPress(e as Object)
    if e.getData() = "who" then
        m.top.go = { "open": "Who", "args": { "people": m.global.people } }
    else
        m.dialog = dialog("Sign out?", "This Roku leaves your Home. To come back it has to be let in again. Nothing is deleted at Home.", ["Stay", "Sign out"], "onSure")
    end if
end sub

sub onSure(e as Object)
    picked = e.getData()
    shutDialog()
    if picked <> 1 then return
    ask("DELETE", "/v1/devices/" + m.global.device.id, invalid, "onOut")
end sub

' Also when Home does not answer: then the admin sees this Roku in the list until it is let go there.
sub onOut()
    m.top.go = { "act": "out" }
end sub
