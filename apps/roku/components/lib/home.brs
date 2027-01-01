' What the pages ask LectusPlay Home, and a title in words and pictures. The questions go through Line, which has the network.

' `on` hears `{code, why, data, text}`; code 0 is no answer at all. What is in `tag` comes back with the question.
function ask(how as String, path as String, body as Dynamic, on as String, tag = {} as Object, patience = 15000 as Integer) as Object
    q = createObject("roSGNode", "Question")
    b = ""
    if body <> invalid then
        if type(body) = "roString" or type(body) = "String" then b = body else b = formatJson(body)
    end if
    q.what = { "how": how, "url": m.global.base + path, "token": m.global.token, "body": b, "patience": patience }
    q.tag = tag
    if on <> "" then q.observeField("answer", on)
    m.global.line.ask = q
    return q
end function

function good(a as Object) as Boolean
    return a.code >= 200 and a.code < 300
end function

' The path of something about the library, for whoever watches. `more` is [name, value, name, value].
function media(path as String, more = [] as Object) as String
    return "/media" + path + query(more)
end function

function live(path as String, more = [] as Object) as String
    return "/v1/live" + path + query(more)
end function

function query(more as Object) as String
    o = "?userId=" + m.global.who
    for n = 0 to more.count() - 2 step 2
        v = more[n + 1]
        if getInterface(v, "ifString") = invalid then v = v.toStr()
        o = o + "&" + more[n] + "=" + v.encodeUriComponent()
    end for
    return o
end function

' An address for the player, which sends no token by itself.
function fileOf(path as String, more as Object) as String
    return m.global.base + media(path, more) + "&ApiKey=" + m.global.token
end function

' What Home itself wrote as an address.
function ownOf(url as String) as String
    o = m.global.base + "/media" + url
    if instr(1, lcase(url), "userid=") = 0 then o = o + "&userId=" + m.global.who
    return o
end function

function imageOf(id as String, kind as String, tag as String, wide as Integer) as String
    return m.global.base + "/media/Items/" + id + "/Images/" + kind + "?tag=" + tag.encodeUriComponent() + "&maxWidth=" + wide.toStr()
end function

function itemsOf(a as Object) as Object
    d = a.data
    if d = invalid then return []
    if getInterface(d, "ifArray") <> invalid then return d
    return listOf(d["Items"])
end function

function wordsFor(a as Object) as String
    if a.code = 404 then return "This is no longer here."
    return "Home does not answer. Is it switched on?"
end function

' ---- a title

function secondsOf(ticks as Dynamic) as Double
    return num(ticks) / 10000000#
end function

function ticksOf(seconds as Dynamic) as LongInteger
    return seconds * 10000000#
end function

function longOf(i as Object) as Double
    return secondsOf(i.RunTimeTicks)
end function

function reached(i as Object) as Double
    return secondsOf(mapOf(i.UserData).PlaybackPositionTicks)
end function

function seen(i as Object) as Boolean
    return yes(mapOf(i.UserData).Played)
end function

function nameOf(i as Object) as String
    if i.Type = "Episode" and txt(i.SeriesName) <> "" then return i.SeriesName
    return txt(i.Name)
end function

' S2 E7
function numberOf(i as Object) as String
    if i.IndexNumber = invalid then return ""
    o = "E" + said(i.IndexNumber)
    if i.ParentIndexNumber <> invalid then o = "S" + said(i.ParentIndexNumber) + " " + o
    return o
end function

function posterOf(i as Object, wide as Integer) as String
    if i.Type = "Episode" and txt(i.SeriesPrimaryImageTag) <> "" then return imageOf(i.SeriesId, "Primary", i.SeriesPrimaryImageTag, wide)
    t = txt(mapOf(i.ImageTags).Primary)
    if t = "" then return ""
    return imageOf(i.Id, "Primary", t, wide)
end function

function backdropOf(i as Object, wide as Integer) as String
    l = listOf(i.BackdropImageTags)
    if l.count() > 0 then return imageOf(i.Id, "Backdrop/0", l[0], wide)
    l = listOf(i.ParentBackdropImageTags)
    if l.count() > 0 then return imageOf(i.ParentBackdropItemId, "Backdrop/0", l[0], wide)
    return ""
end function

function stillOf(i as Object, wide as Integer) as String
    t = mapOf(i.ImageTags)
    if txt(t.Primary) <> "" then return imageOf(i.Id, "Primary", t.Primary, wide)
    if txt(t.Thumb) <> "" then return imageOf(i.Id, "Thumb", t.Thumb, wide)
    return backdropOf(i, wide)
end function

' 2026, Adventure, 1 h 48 min; for an episode its place and its day.
function factsOf(i as Object) as String
    l = []
    if i.Type = "Episode" then
        l.push(numberOf(i))
        l.push(dayOf(txt(i.PremiereDate)))
    else
        if i.ProductionYear <> invalid then l.push(said(i.ProductionYear))
        g = listOf(i.Genres)
        if g.count() > 0 then l.push(g[0])
    end if
    if i.Type = "Series" then
        n = num(i.ChildCount)
        if n = 1 then l.push("1 season")
        if n > 1 then l.push(said(n) + " seasons")
    else if longOf(i) > 0 then
        l.push(lasting(longOf(i)))
    end if
    l.push(txt(i.OfficialRating))
    return joined(l, ", ")
end function

' 7 Nov 2026
function dayOf(t as String) as String
    p = left(t, 10).split("-")
    if p.count() <> 3 then return ""
    return p[2].toInt().toStr() + " " + mid("JanFebMarAprMayJunJulAugSepOctNovDec", p[1].toInt() * 3 - 2, 3) + " " + p[0]
end function

' A card with a poster. What was begun says how much is left.
function posterCard(i as Object) as Object
    c = createObject("roSGNode", "Card")
    c.sort = "poster"
    c.named = nameOf(i)
    c.pic = posterOf(i, 200)
    c.seen = seen(i)
    at = reached(i)
    long = longOf(i)
    if i.Type = "Episode" then
        c.low = numberOf(i)
    else if at > 0 then
        c.low = lasting(most(60, long - at)) + " left"
    end if
    if at > 0 and long > 0 then c.part = at / long
    c.item = i
    return c
end function

' A card with a wide picture and words under it.
function stillCard(i as Object, name as String, under as String) as Object
    c = createObject("roSGNode", "Card")
    c.sort = "still"
    c.named = name
    c.under = under
    c.pic = stillOf(i, 400)
    c.seen = seen(i)
    if reached(i) > 0 and longOf(i) > 0 then c.part = reached(i) / longOf(i)
    c.item = i
    return c
end function

' ---- sounds and subtitles in words

function language(code as Dynamic) as String
    k = lcase(txt(code)).split("-")[0]
    if k = "" or k = "und" then return ""
    all = "en eng English|fr fra fre French|es spa Spanish|de deu ger German|it ita Italian|pt por Portuguese|nl nld dut Dutch|sv swe Swedish|no nor nob Norwegian|da dan Danish|fi fin Finnish|is isl ice Icelandic|pl pol Polish|cs ces cze Czech|sk slk slo Slovak|hu hun Hungarian|ro ron rum Romanian|bg bul Bulgarian|el ell gre Greek|tr tur Turkish|ru rus Russian|uk ukr Ukrainian|sr srp Serbian|hr hrv Croatian|sl slv Slovenian|ar ara Arabic|he heb Hebrew|fa fas per Persian|hi hin Hindi|ta tam Tamil|te tel Telugu|bn ben Bengali|ur urd Urdu|th tha Thai|vi vie Vietnamese|id ind Indonesian|ms msa may Malay|zh zho chi Chinese|ja jpn Japanese|ko kor Korean|ca cat Catalan|eu eus baq Basque|gl glg Galician|la lat Latin|et est Estonian|lv lav Latvian|lt lit Lithuanian|ga gle Irish|cy cym wel Welsh"
    for each line in all.split("|")
        p = line.split(" ")
        for n = 0 to p.count() - 2
            if p[n] = k then return p[p.count() - 1]
        end for
    end for
    return ucase(k)
end function

' "French, 5.1", "English, for hard of hearing"
function trackOf(s as Object, n as Integer) as String
    first = language(s.Language)
    name = txt(s.Title)
    if first = "" then first = name
    if first = "" then first = "Number " + (n + 1).toStr()
    l = [first]
    if name <> "" and instr(1, lcase(name), lcase(first)) = 0 then l.push(name)
    if num(s.Channels) > 2 then l.push(said(s.Channels - 1) + ".1")
    if yes(s.IsHearingImpaired) then l.push("for hard of hearing")
    if yes(s.IsForced) then l.push("only for other languages")
    return joined(l, ", ")
end function

' Where the picture of a person is in the app.
function faceOf(w as Object) as String
    faces = ["sofa", "popcorn", "telly", "bones", "tomcat", "boo", "zorp", "grob", "duke", "baron", "spike", "slice"]
    colors = ["purple", "blue", "sky", "teal", "green", "yellow", "orange", "red", "pink", "berry"]
    n = txt(w.who).toInt()
    f = lcase(txt(w.face))
    c = lcase(txt(w.color))
    if not isIn(f, faces) then f = faces[n mod 12]
    if not isIn(c, colors) then c = colors[n mod 10]
    return "pkg:/images/faces/" + f + "_" + c + ".png"
end function

function isIn(x as String, l as Object) as Boolean
    for each y in l
        if x = y then return true
    end for
    return false
end function
