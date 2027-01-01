' Small helpers for what is on the screen, and for values that may be missing.

' ---- values: what comes from JSON may not be there

function yes(v as Dynamic) as Boolean
    if v = invalid then return false
    if getInterface(v, "ifBoolean") = invalid then return false
    return v
end function

function txt(v as Dynamic) as String
    if v = invalid then return ""
    if getInterface(v, "ifString") <> invalid then return v
    return ""
end function

function num(v as Dynamic) as Dynamic
    if v = invalid then return 0
    if getInterface(v, "ifInt") <> invalid or getInterface(v, "ifLongInt") <> invalid or getInterface(v, "ifFloat") <> invalid or getInterface(v, "ifDouble") <> invalid then return v
    return 0
end function

function listOf(v as Dynamic) as Object
    if v = invalid then return []
    if getInterface(v, "ifArray") = invalid then return []
    return v
end function

function mapOf(v as Dynamic) as Object
    if v = invalid then return {}
    if getInterface(v, "ifAssociativeArray") = invalid then return {}
    return v
end function

function least(a as Dynamic, b as Dynamic) as Dynamic
    if a < b then return a
    return b
end function

function most(a as Dynamic, b as Dynamic) as Dynamic
    if a > b then return a
    return b
end function

' A whole number in words.
function said(n as Dynamic) as String
    return int(n).toStr()
end function

function joined(l as Object, between as String) as String
    o = ""
    for each x in l
        if x <> "" then
            if o <> "" then o = o + between
            o = o + x
        end if
    end for
    return o
end function

' ---- what the device keeps

function kept(k as String) as String
    s = createObject("roRegistrySection", "lectusplay")
    if s.exists(k) then return s.read(k)
    return ""
end function

sub keep(k as String, v as String)
    s = createObject("roRegistrySection", "lectusplay")
    if v = "" then s.delete(k) else s.write(k, v)
    s.flush()
end sub

' ---- time

function two(n as Integer) as String
    if n < 10 then return "0" + n.toStr()
    return n.toStr()
end function

' 38:12, or 2:29:00.
function clock(seconds as Dynamic) as String
    s = int(most(0, seconds))
    h = int(s / 3600)
    k = int(s / 60) mod 60
    if h > 0 then return h.toStr() + ":" + two(k) + ":" + two(s mod 60)
    return k.toStr() + ":" + two(s mod 60)
end function

' 1 h 48 min.
function lasting(seconds as Dynamic) as String
    k = int(most(1, int(seconds / 60 + 0.5)))
    h = int(k / 60)
    if h = 0 then return k.toStr() + " min"
    if k mod 60 = 0 then return h.toStr() + " h"
    return h.toStr() + " h " + (k mod 60).toStr() + " min"
end function

function nowSeconds() as Integer
    return createObject("roDateTime").asSeconds()
end function

' 20:15 here, of milliseconds as Home writes them.
function hour(ms as Dynamic) as String
    d = createObject("roDateTime")
    d.fromSeconds(int(ms / 1000#))
    d.toLocalTime()
    return d.getHours().toStr() + ":" + two(d.getMinutes())
end function

' ---- what is drawn

function mk(kind as String, parent as Object, fields as Object) as Object
    n = createObject("roSGNode", kind)
    n.setFields(fields)
    if parent <> invalid then parent.appendChild(n)
    return n
end function

sub face(l as Object, size as Integer, bold as Boolean)
    if bold then l.font = "font:MediumBoldSystemFont" else l.font = "font:MediumSystemFont"
    l.font.size = size
end sub

' One line; `wide` 0 is as wide as the words.
function words(parent as Object, text as String, x as Integer, y as Integer, wide as Integer, size as Integer, bold as Boolean) as Object
    l = mk("Label", parent, { "text": text, "translation": [x, y], "width": wide, "color": "0xFFFFFFFF" })
    face(l, size, bold)
    return l
end function

' Several lines, cut after `lines`.
function story(parent as Object, text as String, x as Integer, y as Integer, wide as Integer, size as Integer, lines as Integer) as Object
    l = words(parent, text, x, y, wide, size, false)
    l.wrap = true
    l.maxLines = lines
    l.lineSpacing = 6
    l.color = "0xCFC9DBFF"
    return l
end function

function picture(parent as Object, uri as String, x as Integer, y as Integer, wide as Integer, high as Integer) as Object
    return mk("Poster", parent, { "translation": [x, y], "width": wide, "height": high, "loadDisplayMode": "scaleToFill", "uri": uri })
end function

function icon(parent as Object, name as String, x as Integer, y as Integer, size as Integer) as Object
    return picture(parent, "pkg:/images/icons/" + name + ".png", x, y, size, size)
end function

function wideOf(l as Object) as Integer
    return int(l.boundingRect()["width"] + 0.5)
end function

sub empty(n as Object)
    n.removeChildrenIndex(n.getChildCount(), 0)
end sub

' Rows of cards; each card is drawn by Tile.
function rowList(parent as Object, x as Integer, y as Integer, wide as Integer) as Object
    r = mk("RowList", parent, {
        "translation": [x, y], "itemComponentName": "Tile", "itemSize": [wide, 400], "numRows": 3,
        "rowItemSize": [[200, 300]], "rowItemSpacing": [[16, 0]], "itemSpacing": [0, 0], "rowLabelOffset": [[0, 14]], "showRowLabel": [true],
        "rowFocusAnimationStyle": "floatingFocus", "vertFocusAnimationStyle": "fixedFocus", "drawFocusFeedback": false, "rowLabelColor": "0xFFFFFFFF"
    })
    r.rowLabelFont = "font:MediumBoldSystemFont"
    r.rowLabelFont.size = 32
    return r
end function

' Puts rows into the list: [{title, high, size: [w, h], cards}]. Every row is as high as it needs.
sub fillRows(r as Object, l as Object)
    all = createObject("roSGNode", "ContentNode")
    highs = []
    sizes = []
    labels = []
    for each x in l
        n = all.createChild("ContentNode")
        n.title = x.title
        for each c in x.cards
            n.appendChild(c)
        end for
        highs.push(x.high)
        sizes.push(x.size)
        labels.push(x.title <> "")
    end for
    r.rowHeights = highs
    r.rowItemSize = sizes
    r.showRowLabel = labels
    r.content = all
end sub

' The card under the highlight, or invalid.
function litCard(r as Object) as Object
    at = r.rowItemFocused
    if r.content = invalid or at = invalid then return invalid
    if at.count() < 2 then return invalid
    n = r.content.getChild(at[0])
    if n = invalid then return invalid
    return n.getChild(at[1])
end function

function pickedCard(r as Object) as Object
    at = r.rowItemSelected
    if r.content = invalid or at = invalid then return invalid
    n = r.content.getChild(at[0])
    if n = invalid then return invalid
    return n.getChild(at[1])
end function

function timer(seconds as Float, again as Boolean, on as String) as Object
    t = mk("Timer", m.top, { "duration": seconds, "repeat": again })
    t.observeField("fire", on)
    return t
end function

' A question with two answers or more, in Roku's own window. `on` hears which button it was.
function dialog(title as String, text as String, buttons as Object, on as String) as Object
    d = createObject("roSGNode", "StandardMessageDialog")
    d.title = title
    d.message = [text]
    d.buttons = buttons
    d.observeField("buttonSelected", on)
    m.top.getScene().dialog = d
    return d
end function

' Roku's own keyboard.
function typing(title as String, text as String, secret as Boolean, button as String, on as String) as Object
    d = createObject("roSGNode", "StandardKeyboardDialog")
    d.title = title
    d.text = text
    d.buttons = [button, "Cancel"]
    d.textEditBox.maxTextLength = 120
    d.textEditBox.secureMode = secret
    d.observeField("buttonSelected", on)
    m.top.getScene().dialog = d
    return d
end function

sub shutDialog()
    d = m.top.getScene().dialog
    if d <> invalid then d.close = true
end sub

' Posters under each other, so many in a row, as rows for `fillRows`. Only the first has the title.
function gridRows(cards as Object, fit as Integer, title as String) as Object
    l = []
    row = invalid
    for n = 0 to cards.count() - 1
        if n mod fit = 0 then
            row = { "title": "", "high": 332, "size": [200, 300], "cards": [] }
            if n = 0 and title <> "" then
                row.title = title
                row.high = 392
            end if
            l.push(row)
        end if
        row.cards.push(cards[n])
    end for
    return l
end function

' More of them, at the end of what is there.
sub moreRows(r as Object, cards as Object, fit as Integer)
    for each x in gridRows(cards, fit, "")
        n = r.content.createChild("ContentNode")
        for each c in x.cards
            n.appendChild(c)
        end for
    end for
end sub
