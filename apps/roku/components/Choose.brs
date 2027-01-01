' A list at the right edge to choose from, over the movie. args: {title, sort, list: [{name, on}]}; the page under it hears {sort, at}.

sub init()
    m.top.above = true
    mk("Rectangle", m.top, { "translation": [1200, 0], "width": 720, "height": 1080, "color": "0x0B0A0FF2" })
    m.title = words(m.top, "", 1260, 90, 600, 44, true)
    m.list = mk("MarkupList", m.top, { "translation": [1240, 180], "itemComponentName": "LineTile", "itemSize": [620, 76], "itemSpacing": [0, 6], "numRows": 10, "drawFocusFeedback": false, "vertFocusAnimationStyle": "floatingFocus" })
    m.list.observeField("itemSelected", "onPick")
    m.top.observeField("args", "begin")
    m.top.observeField("shown", "focus")
end sub

sub focus()
    m.list.setFocus(true)
end sub

sub begin()
    a = m.top.args
    m.title.text = a.title
    all = createObject("roSGNode", "ContentNode")
    at = 0
    for n = 0 to a.list.count() - 1
        c = all.createChild("Card")
        c.sort = "choice"
        c.named = a.list[n].name
        c.picked = yes(a.list[n].on)
        if c.picked then at = n
    end for
    m.list.content = all
    m.list.jumpToItem = at
end sub

sub onPick()
    m.top.told = { "sort": m.top.args.sort, "at": m.list.itemSelected }
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    ' Nothing but Back leads out of it.
    return key <> "back"
end function
