' Live TV: the groups, their channels with what is on now, and what comes next on the one under the highlight.
' Home has put the lists together: names, order and what is hidden are as this person has them.

sub init()
    m.top.menu = true
    m.top.place = "live"
    m.groups = mk("MarkupList", m.top, { "translation": [150, 60], "itemComponentName": "LineTile", "itemSize": [360, 68], "itemSpacing": [0, 6], "numRows": 13, "drawFocusFeedback": false, "vertFocusAnimationStyle": "floatingFocus" })
    m.list = mk("MarkupList", m.top, { "translation": [540, 60], "itemComponentName": "LineTile", "itemSize": [740, 100], "itemSpacing": [0, 8], "numRows": 9, "drawFocusFeedback": false, "vertFocusAnimationStyle": "floatingFocus" })
    m.told = mk("Group", m.top, { "translation": [1330, 76] })
    m.say = story(m.top, "", 560, 80, 700, 34, 3)
    m.groups.observeField("itemFocused", "onGroup")
    m.list.observeField("itemFocused", "onChannel")
    m.list.observeField("itemSelected", "onPick")
    m.soon = timer(0.3, false, "choose")
    m.slow = timer(0.35, false, "tell")
    m.later = timer(5, false, "load")
    m.minute = timer(60, true, "fresh")
    m.minute.control = "start"
    m.top.observeField("args", "load")
    m.top.observeField("shown", "focus")
    m.top.observeField("closed", "onClosed")
    m.l = []
    m.group = invalid
    m.right = false
    m.round = 0
    m.asking = false
    m.total = 0
end sub

sub onClosed()
    m.round = -1
    m.later.control = "stop"
    m.minute.control = "stop"
end sub

sub focus()
    if m.right then m.list.setFocus(true) else m.groups.setFocus(true)
end sub

sub load()
    ask("GET", live(""), invalid, "onGroups", {}, 120000)
end sub

sub onGroups(e as Object)
    a = e.getData()
    if m.round < 0 then return
    if not good(a) then
        if a.code = 401 then return
        m.say.text = wordsFor(a)
        m.later.control = "start"
        return
    end if
    if num(a.data["count"]) = 0 then
        m.say.text = "No channels here"
        return
    end if
    ' The favourites first when there are any, then all, the own groups, and those of the service.
    l = []
    every = { "id": "", "name": "All channels" }
    for each g in listOf(a.data.groups)
        if g.id = "hearts" then
            if g["count"] > 0 then l.push(g)
            l.push(every)
        else
            l.push(g)
        end if
    end for
    m.l = l
    content = createObject("roSGNode", "ContentNode")
    for each g in l
        c = content.createChild("Card")
        c.sort = "group"
        c.named = g.name
    end for
    m.groups.content = content
    take(l[0].id)
    ' At once into the channels, as the first of them is what most want.
    m.right = true
    focus()
end sub

sub onGroup()
    if not m.right then m.soon.control = "start"
end sub

sub choose()
    n = m.groups.itemFocused
    if n >= 0 and n < m.l.count() then
        if m.l[n].id <> m.group then take(m.l[n].id)
    end if
end sub

sub take(id as String)
    m.group = id
    m.round = m.round + 1
    m.channels = []
    m.total = 0
    m.list.content = invalid
    m.asking = true
    part(0)
end sub

sub part(from as Integer)
    ask("GET", live("/channels", ["group", m.group, "from", from, "most", 60]), invalid, "onPart", { "round": m.round, "from": from }, 120000)
end sub

sub onPart(e as Object)
    a = e.getData()
    t = e.getRoSGNode().tag
    if t.round <> m.round then return
    m.asking = false
    if not good(a) then
        if t.from = 0 then m.say.text = wordsFor(a)
        return
    end if
    m.say.text = ""
    m.total = num(a.data["count"])
    content = m.list.content
    if content = invalid then content = createObject("roSGNode", "ContentNode")
    l = listOf(a.data.channels)
    for n = 0 to l.count() - 1
        k = t.from + n
        m.channels[k] = l[n]
        c = channelCard(l[n])
        if k < content.getChildCount() then content.replaceChild(c, k) else content.appendChild(c)
    end for
    if m.list.content = invalid then m.list.content = content
    if m.total = 0 then m.say.text = "Nothing here"
    m.slow.control = "start"
end sub

function channelCard(x as Object) as Object
    c = createObject("roSGNode", "Card")
    c.sort = "channel"
    c.named = x.name
    if num(x.number) > 0 then c.low = said(x.number)
    if txt(x.picture) <> "" then c.pic = m.global.base + x.picture + "?ApiKey=" + m.global.token
    c.picked = yes(x.heart)
    if x.now <> invalid then
        c.under = txt(x.now.name)
        c.part = partNow(x.now)
    end if
    return c
end function

' How much of a programme is over, 0 to 1.
function partNow(p as Object) as Float
    if p.stop <= p.start then return 0
    return most(0, least(1, (nowSeconds() - p.start / 1000#) / ((p.stop - p.start) / 1000#)))
end function

' What was on is over: the part with the highlight once more.
sub fresh()
    if m.top.visible and m.list.content <> invalid and not m.asking then part(int(most(0, m.list.itemFocused) / 60) * 60)
end sub

sub onChannel()
    m.slow.control = "start"
    if m.asking or m.list.content = invalid then return
    n = m.list.content.getChildCount()
    if n < m.total and m.list.itemFocused > n - 20 then
        m.asking = true
        part(n)
    end if
end sub

' ---- what is on, and what follows

sub tell()
    n = m.list.itemFocused
    if n < 0 or n >= m.channels.count() then return
    x = m.channels[n]
    draw(x, [])
    ask("GET", live("/guide", ["id", x.id]), invalid, "onGuide", { "id": x.id })
end sub

sub onGuide(e as Object)
    a = e.getData()
    n = m.list.itemFocused
    if m.round < 0 or not good(a) or n < 0 or n >= m.channels.count() then return
    if m.channels[n].id = e.getRoSGNode().tag.id then draw(m.channels[n], listOf(a.data.programmes))
end sub

sub draw(x as Object, l as Object)
    empty(m.told)
    t = words(m.told, x.name, 0, 0, 540, 28, true)
    t.color = "0xB8B2C6FF"
    y = 46
    if x.now = invalid then
        words(m.told, x.name, 0, y, 540, 44, true)
        y = y + 70
    else
        t = words(m.told, txt(x.now.name), 0, y, 540, 44, true)
        t.wrap = true
        t.maxLines = 2
        y = y + int(t.boundingRect()["height"]) + 14
        words(m.told, hour(x.now.start) + " to " + hour(x.now.stop), 0, y, 540, 28, true)
        y = y + 50
        if txt(x.now.about) <> "" then
            t = story(m.told, x.now.about, 0, y, 540, 26, 5)
            y = y + int(t.boundingRect()["height"]) + 30
        end if
    end if
    sign = "heart"
    text = "Press * for your favourites"
    if yes(x.heart) then
        sign = "heart_full"
        text = "In your favourites"
    end if
    i = icon(m.told, sign, 0, y, 32)
    i.blendColor = "0xA37BF5FF"
    t = words(m.told, text, 48, y, 490, 26, false)
    t.color = "0xB8B2C6FF"
    y = y + 70
    many = 0
    for each p in l
        if p.start / 1000# > nowSeconds() and many < 8 and y < 960 then
            t = words(m.told, hour(p.start), 0, y, 90, 26, false)
            t.color = "0xB8B2C6FF"
            words(m.told, txt(p.name), 100, y, 440, 26, true)
            y = y + 46
            many = many + 1
        end if
    end for
end sub

sub onPick()
    n = m.list.itemSelected
    if n < 0 or n >= m.channels.count() then return
    m.top.go = { "open": "Channel", "args": { "group": m.group, "at": n, "many": m.total, "channel": m.channels[n] } }
end sub

' A favourite, or none any more.
sub heart()
    n = m.list.itemFocused
    if n < 0 or n >= m.channels.count() then return
    x = m.channels[n]
    x.heart = not yes(x.heart)
    m.list.content.replaceChild(channelCard(x), n)
    draw(x, [])
    ask("POST", live("/heart"), { "id": x.id, "on": x.heart }, "onHeart")
end sub

sub onHeart(e as Object)
    if not good(e.getData()) then m.top.go = { "act": "note", "text": "That did not work" }
    fresh()
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press then return false
    if key = "right" and not m.right and m.list.content <> invalid then
        choose()
        m.right = true
        focus()
        return true
    end if
    if (key = "left" or key = "back") and m.right then
        m.right = false
        focus()
        return true
    end if
    if key = "options" and m.right then
        heart()
        return true
    end if
    return false
end function
