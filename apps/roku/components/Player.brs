' Playing a movie or an episode. Home says how: the file as it is, or changed into what this Roku plays. args: {item, from}; `from` -1 is where it was.

sub init()
    m.video = mk("Video", m.top, { "width": 1920, "height": 1080, "enableUI": false, "notificationInterval": 0.5 })
    m.video.observeField("state", "onState")
    m.video.observeField("availableSubtitleTracks", "applyWords")
    m.before = m.video.globalCaptionMode
    m.info = mk("Group", m.top, { "visible": false })
    picture(m.info, "pkg:/images/shade.png", 0, 0, 1920, 1080)
    m.name = words(m.info, "", 90, 70, 1300, 52, true)
    m.fact = words(m.info, "", 90, 140, 1300, 30, false)
    m.fact.color = "0xCFC9DBFF"
    m.clock = words(m.info, "", 1430, 76, 400, 34, true)
    m.clock.horizAlign = "right"
    m.ends = words(m.info, "", 1430, 124, 400, 26, false)
    m.ends.horizAlign = "right"
    m.ends.color = "0xCFC9DBFF"
    mk("Rectangle", m.info, { "translation": [90, 850], "width": 1740, "height": 8, "color": "0xFFFFFF40" })
    m.part = mk("Rectangle", m.info, { "translation": [90, 850], "width": 0, "height": 8, "color": "0xA37BF5FF" })
    m.knob = mk("Poster", m.info, { "translation": [78, 842], "width": 24, "height": 24, "uri": "pkg:/images/circle.png" })
    m.left = words(m.info, "", 90, 800, 600, 28, true)
    m.buttons = mk("Buttons", m.info, { "translation": [90, 882], "spread": 1740 })
    m.more = words(m.info, "", 90, 1014, 600, 28, true)
    m.more.color = "0xCFC9DBFF"
    m.buttons.observeField("press", "onPress")
    m.offer = mk("Group", m.top, { "translation": [1480, 690], "visible": false })
    m.offerBack = mk("Poster", m.offer, { "uri": "pkg:/images/pill.9.png", "width": 350, "height": 76, "blendColor": "0x7C3AEDFF" })
    m.offerWords = words(m.offer, "", 0, 0, 350, 30, true)
    m.offerWords.height = 76
    m.offerWords.horizAlign = "center"
    m.offerWords.vertAlign = "center"
    m.say = story(m.top, "", 360, 470, 1200, 38, 4)
    m.say.horizAlign = "center"
    m.spin = mk("BusySpinner", m.top, { "translation": [928, 508], "visible": false })
    m.spin.poster.uri = "pkg:/images/icons/sync.png"
    m.spin.poster.width = 64
    m.spin.poster.height = 64
    m.beat = timer(0.5, true, "tick")
    m.rest = timer(4, false, "onRest")
    m.landing = timer(0.6, false, "land")
    m.held = timer(0.25, true, "onHeld")
    m.top.focusable = true
    m.top.observeField("args", "start")
    m.top.observeField("shown", "focus")
    m.top.observeField("heard", "onHeard")
    m.top.observeField("closed", "onClosed")
    m.session = ""
    m.turn = 0
    m.going = true
    m.over = false
    m.round = 0
end sub

sub focus()
    m.top.setFocus(true)
end sub

sub start()
    a = m.top.args
    from = -1
    if a.from <> invalid then from = a.from
    m.beat.control = "start"
    begin(a.item, from)
end sub

sub begin(i as Object, from as Dynamic)
    m.i = i
    m.from = from
    m.way = 0
    m.sound = invalid
    m.burn = invalid
    m.line = invalid
    m.src = invalid
    m.long = 0
    m.goal = 0
    m.target = invalid
    m.marks = []
    m.no = {}
    m.near = []
    m.place = -1
    m.saved = -1
    m.beats = 0
    m.failed = false
    m.offered = ""
    m.round = m.round + 1
    m.say.text = ""
    head()
    busy(true)
    tag = { "round": m.round }
    ask("GET", media("/Items/" + i.Id), invalid, "onItem", tag)
    ask("GET", media("/MediaSegments/" + i.Id), invalid, "onMarks", tag)
end sub

function isOld(e as Object) as Boolean
    return m.over or e.getRoSGNode().tag.round <> m.round
end function

sub onItem(e as Object)
    a = e.getData()
    if isOld(e) then return
    if not good(a) then
        if a.code <> 401 then oops(wordsFor(a))
        return
    end if
    m.i = a.data
    if m.from < 0 then
        m.from = reached(m.i)
        if seen(m.i) then m.from = 0
    end if
    head()
    play()
    if m.i.Type = "Episode" and txt(m.i.SeriesId) <> "" then ask("GET", media("/Shows/" + m.i.SeriesId + "/Episodes"), invalid, "onNear", { "round": m.round })
end sub

sub onMarks(e as Object)
    if isOld(e) or not good(e.getData()) then return
    for each s in itemsOf(e.getData())
        m.marks.push({ "sort": s.Type, "from": secondsOf(s.StartTicks), "till": secondsOf(s.EndTicks) })
    end for
end sub

sub onNear(e as Object)
    if isOld(e) or not good(e.getData()) then return
    m.near = itemsOf(e.getData())
    for n = 0 to m.near.count() - 1
        if m.near[n].Id = m.i.Id then m.place = n
    end for
    tools()
end sub

function beside(by as Integer) as Dynamic
    if m.place < 0 or m.place + by < 0 or m.place + by >= m.near.count() then return invalid
    return m.near[m.place + by]
end function

' ---- how it is played

' Asks Home how to play it, from where it is now.
sub play()
    shut()
    busy(true)
    m.turn = m.turn + 1
    ' From here on the place is this one, until the picture is there.
    m.goal = most(0, m.from)
    body = { "UserId": m.global.who, "DeviceProfile": profileOf(m.way), "StartTimeTicks": ticksOf(m.goal), "EnableDirectPlay": (m.way = 0), "EnableDirectStream": (m.way = 0) }
    if m.src <> invalid then body["MediaSourceId"] = m.src.Id
    if m.sound <> invalid then body["AudioStreamIndex"] = m.sound
    if m.burn <> invalid then body["SubtitleStreamIndex"] = m.burn
    ask("POST", media("/Items/" + m.i.Id + "/PlaybackInfo"), body, "onWay", { "round": m.round, "turn": m.turn }, 30000)
end sub

sub onWay(e as Object)
    a = e.getData()
    if isOld(e) or e.getRoSGNode().tag.turn <> m.turn then return
    if not good(a) then
        if a.why = "time" then
            m.top.go = { "act": "timeup" }
        else if a.code <> 401 then
            oops(wordsFor(a))
        end if
        return
    end if
    l = listOf(a.data.MediaSources)
    if l.count() = 0 then
        oops("This movie has no file.")
        return
    end if
    s = l[0]
    m.src = s
    if m.sound = invalid then
        ' The language somebody chose last time, when this movie has it and does not begin with it.
        m.sound = -1
        if s.DefaultAudioStreamIndex <> invalid then m.sound = s.DefaultAudioStreamIndex
        want = kept("sound")
        mine = invalid
        first = invalid
        for each x in streams("Audio")
            if x.Index = m.sound then mine = x
            if first = invalid and want <> "" and language(x.Language) = want then first = x
        end for
        if mine <> invalid and first <> invalid then
            if language(mine.Language) <> want then
                m.sound = first.Index
                play()
                return
            end if
        end if
        if m.sound < 0 then m.sound = invalid
    end if
    direct = yes(s.SupportsDirectPlay)
    if not direct and txt(s.TranscodingUrl) = "" then
        why = listOf(s.LectusWhy)
        text = "This TV cannot play this movie as it is."
        if why.count() > 0 then text = why[0].replace("The device", "This TV")
        cannot = txt(s.LectusCannot)
        if cannot = "" then cannot = "Home cannot change it."
        oops(text + " " + cannot)
        return
    end if
    m.direct = direct
    m.session = a.data.PlaySessionId
    m.long = secondsOf(s.RunTimeTicks)
    if m.long = 0 then m.long = longOf(m.i)
    c = createObject("roSGNode", "ContentNode")
    c.title = nameOf(m.i)
    if direct then
        c.url = fileOf("/Videos/" + m.i.Id + "/stream", ["static", "true", "mediaSourceId", s.Id])
        c.streamFormat = "mp4"
        if instr(1, lcase(txt(s.Container)), "mk") > 0 then c.streamFormat = "mkv"
    else
        c.url = ownOf(s.TranscodingUrl)
        c.streamFormat = "hls"
    end if
    c.playStart = int(m.goal)
    subs = []
    for each x in streams("Subtitle")
        if yes(x.IsTextSubtitleStream) then subs.push({ "TrackName": wordsUrl(x), "Language": left(txt(x.Language) + "und", 3), "Description": txt(x.Title) })
    end for
    c.subtitleTracks = subs
    m.video.content = c
    m.video.control = "play"
    if m.line = invalid then firstWords()
    applyWords()
    tools()
    tell("")
end sub

function streams(sort as String) as Object
    l = []
    if m.src = invalid then return l
    for each x in listOf(m.src.MediaStreams)
        if x.Type = sort then l.push(x)
    end for
    return l
end function

function wordsUrl(x as Object) as String
    return fileOf("/Videos/" + m.i.Id + "/" + m.src.Id + "/Subtitles/" + said(x.Index) + "/0/Stream.srt", [])
end function

' Subtitles at the start: of the language chosen last time, or those that belong to the movie in any case.
sub firstWords()
    want = kept("subs")
    m.line = -1
    for each x in streams("Subtitle")
        if yes(x.IsTextSubtitleStream) and m.line < 0 and want <> "" and language(x.Language) = want and not yes(x.IsForced) then m.line = x.Index
    end for
    for each x in streams("Subtitle")
        if yes(x.IsTextSubtitleStream) and m.line < 0 and yes(x.IsForced) then m.line = x.Index
    end for
end sub

' The Roku draws them, as its owner wants them to look. It may call a track a little different than it was given, so the address is looked for in its names.
sub applyWords()
    if m.src = invalid or m.line = invalid then return
    url = ""
    for each x in streams("Subtitle")
        if x.Index = m.line and yes(x.IsTextSubtitleStream) then url = wordsUrl(x)
    end for
    if url = "" then
        m.video.globalCaptionMode = "Off"
        return
    end if
    name = url
    for each t in listOf(m.video.availableSubtitleTracks)
        if instr(1, txt(t.TrackName), url) > 0 then name = t.TrackName
    end for
    m.video.globalCaptionMode = "On"
    if m.video.subtitleTrack <> name then m.video.subtitleTrack = name
end sub

' What plays now is over, and Home may stop changing it.
sub shut()
    m.global.plays = false
    if m.session = "" then return
    tell("/Stopped")
    m.session = ""
    m.video.control = "stop"
end sub

sub tell(what as String)
    if m.session = "" then return
    way = "Transcode"
    if m.direct then way = "DirectPlay"
    ask("POST", media("/Sessions/Playing" + what), { "ItemId": m.i.Id, "MediaSourceId": m.src.Id, "PlaySessionId": m.session, "PositionTicks": ticksOf(here()), "IsPaused": (m.video.state = "paused"), "PlayMethod": way }, "")
end sub

' Where it is, for Continue on every device.
sub save()
    at = here()
    if m.src = invalid or m.goal >= 0 or m.i.Type = "Trailer" or abs(at - m.saved) < 1 then return
    m.saved = at
    ask("POST", media("/UserItems/" + m.i.Id + "/UserData"), { "PlaybackPositionTicks": ticksOf(at) }, "")
end sub

' The place in seconds. Until the picture is there it is the one it begins at.
function here() as Dynamic
    if m.goal >= 0 then return m.goal
    return m.video.position
end function

sub onState()
    s = m.video.state
    if m.session = "" or m.over then return
    m.global.plays = (s = "playing")
    if s = "playing" then
        m.goal = -1
        busy(false)
        tell("/Progress")
    else if s = "buffering" then
        busy(true)
    else if s = "paused" then
        busy(false)
        show()
        save()
        tell("/Progress")
    else if s = "finished" then
        save()
        if beside(1) <> invalid then turnTo(beside(1)) else leave()
    else if s = "error" then
        ' What it got it cannot play: Home changes it, first a little, then into what every Roku plays.
        m.from = here()
        m.way = m.way + 1
        if m.way < 3 then play() else oops("This TV cannot play this movie.")
    end if
end sub

sub turnTo(i as Object)
    save()
    shut()
    hide()
    m.offer.visible = false
    begin(i, -1)
end sub

sub leave()
    m.top.go = { "act": "back" }
end sub

sub onClosed()
    save()
    shut()
    m.over = true
    m.beat.control = "stop"
    m.held.control = "stop"
    m.video.globalCaptionMode = m.before
end sub

sub oops(text as String)
    busy(false)
    shut()
    m.failed = true
    hide()
    m.say.text = text
end sub

sub busy(on as Boolean)
    m.spin.visible = on
    if on then m.spin.control = "start" else m.spin.control = "stop"
end sub

' ---- what is shown

sub head()
    m.name.text = nameOf(m.i)
    t = factsOf(m.i)
    if m.i.Type = "Episode" then t = joined([numberOf(m.i), txt(m.i.Name)], "  ")
    m.fact.text = t
end sub

sub tools()
    l = []
    if beside(-1) <> invalid then l.push({ "id": "previous", "icon": "previous", "text": "Previous episode", "side": "middle" })
    if m.going = false then
        l.push({ "id": "play", "icon": "play", "text": "Play", "side": "middle", "main": true })
    else
        l.push({ "id": "play", "icon": "pause", "text": "Pause", "side": "middle", "main": true })
    end if
    if beside(1) <> invalid then l.push({ "id": "next", "icon": "next", "text": "Next episode", "side": "middle" })
    if streams("Audio").count() > 1 then l.push({ "id": "sound", "icon": "sound", "text": "Audio", "side": "right" })
    if streams("Subtitle").count() > 0 then l.push({ "id": "subs", "icon": "subs", "text": "Subtitles", "side": "right" })
    m.more.text = ""
    if m.near.count() > 1 then m.more.text = "Episodes: press down"
    m.buttons.list = l
end sub

sub show()
    m.info.visible = true
    draw()
    m.rest.control = "start"
end sub

sub hide()
    m.info.visible = false
    if m.buttons.isInFocusChain() then m.top.setFocus(true)
end sub

sub onRest()
    if m.video.state = "playing" and m.target = invalid then hide()
end sub

sub draw()
    at = here()
    if m.target <> invalid then at = m.target
    wide = 0
    if m.long > 0 then wide = int(1740 * least(1, at / m.long))
    m.part.width = wide
    m.knob.translation = [78 + wide, 842]
    m.left.text = clock(at) + " / " + clock(m.long)
    going = (m.video.state <> "paused")
    if m.going <> going then
        m.going = going
        tools()
    end if
    now = nowSeconds()
    m.clock.text = hour(now * 1000#)
    m.ends.text = ""
    if m.long > 0 then m.ends.text = "Ends " + hour((now + m.long - at) * 1000#)
end sub

sub tick()
    if m.over or m.src = invalid or m.failed then return
    if m.info.visible then draw()
    if m.video.state = "playing" then
        m.beats = m.beats + 1
        if m.beats mod 20 = 0 then
            save()
            tell("/Progress")
        end if
    end if
    propose()
end sub

' ---- skipping, and the next episode

sub propose()
    at = here()
    names = { "Intro": "Skip intro", "Recap": "Skip recap", "Commercial": "Skip ad" }
    key = ""
    text = ""
    credits = invalid
    for each s in m.marks
        if key = "" and names[s.sort] <> invalid and at >= s.from and at < s.till - 2 then
            key = s.sort + int(s.from).toStr()
            text = names[s.sort]
            m.till = s.till
        end if
        if s.sort = "Outro" and credits = invalid then credits = s.from
    end for
    if key = "" and m.long > 120 and m.goal < 0 and beside(1) <> invalid then
        if credits = invalid then credits = m.long - 20
        if at >= credits then
            key = "next"
            text = "Next episode"
        end if
    end if
    if key <> "" then
        if m.no[key] <> invalid or m.info.visible or m.target <> invalid then key = ""
    end if
    if key <> m.offered then
        m.offered = key
        m.since = 0
        m.offer.visible = (key <> "")
    end if
    if key = "" then return
    if key = "next" and m.video.state = "playing" then
        m.since = m.since + 0.5
        text = text + " in " + int(most(1, 10.5 - m.since)).toStr()
        if m.since >= 10 then
            accept()
            return
        end if
    end if
    m.offerWords.text = text
end sub

sub accept()
    if m.offered = "next" then
        turnTo(beside(1))
    else
        m.no[m.offered] = true
        seek(m.till)
    end if
end sub

' ---- moving in it

' Goes there once no more keys come.
sub seek(to_ as Dynamic)
    if m.src = invalid or m.failed then return
    if m.long > 0 then to_ = least(m.long - 2, to_)
    m.target = most(0, to_)
    show()
    m.landing.control = "start"
end sub

sub land()
    if m.target = invalid then return
    t = m.target
    m.target = invalid
    if m.goal >= 0 then
        ' It has not begun yet: from there, then.
        m.from = t
        play()
    else
        m.video.seek = t
        if m.video.state = "paused" then m.video.control = "resume"
    end if
    show()
end sub

sub jump(by as Integer)
    at = here()
    if m.target <> invalid then at = m.target
    seek(at + by)
end sub

' Held down, it goes faster and faster.
sub onHeld()
    m.holds = m.holds + 1
    if m.holds > 1 then jump(m.by * int(least(12, 1 + m.holds / 6)))
end sub

' ---- choosing

sub onPress(e as Object)
    id = e.getData()
    m.rest.control = "start"
    if id = "previous" then
        turnTo(beside(-1))
    else if id = "next" then
        turnTo(beside(1))
    else if id = "play" then
        pause()
        show()
    else
        choose(id)
    end if
end sub

sub choose(id as String)
    l = []
    titles = { "sound": "Audio", "subs": "Subtitles", "episodes": "Episodes" }
    if id = "sound" then
        all = streams("Audio")
        for n = 0 to all.count() - 1
            on = false
            if m.sound <> invalid then on = (all[n].Index = m.sound)
            l.push({ "name": trackOf(all[n], n), "on": on })
        end for
    else if id = "subs" then
        all = streams("Subtitle")
        now = -1
        if m.line <> invalid then now = m.line
        l.push({ "name": "Off", "on": (now < 0) })
        for n = 0 to all.count() - 1
            l.push({ "name": trackOf(all[n], n), "on": (all[n].Index = now) })
        end for
    else
        for n = 0 to m.near.count() - 1
            l.push({ "name": numberOf(m.near[n]) + "  " + txt(m.near[n].Name), "on": (n = m.place) })
        end for
    end if
    if l.count() > 0 then m.top.go = { "open": "Choose", "args": { "sort": id, "title": titles[id], "list": l } }
end sub

sub onHeard()
    h = m.top.heard
    if h.sort = "episodes" then
        if h.at <> m.place then turnTo(m.near[h.at])
    else if h.sort = "sound" then
        s = streams("Audio")[h.at]
        keep("sound", language(s.Language))
        if m.sound <> invalid then
            if m.sound = s.Index then return
        end if
        ' Home gives it as the only one.
        m.sound = s.Index
        m.from = here()
        play()
    else
        burned = m.burn <> invalid
        m.burn = invalid
        m.line = -1
        if h.at = 0 then
            keep("subs", "")
        else
            s = streams("Subtitle")[h.at - 1]
            keep("subs", language(s.Language))
            m.line = s.Index
            if not yes(s.IsTextSubtitleStream) then m.burn = s.Index
        end if
        ' Pictures of words have to be painted into the movie by Home.
        if burned or m.burn <> invalid then
            m.from = here()
            play()
        end if
        applyWords()
    end if
end sub

' ---- keys

sub pause()
    if m.target <> invalid then
        land()
    else if m.video.state = "paused" then
        m.video.control = "resume"
        show()
    else
        m.video.control = "pause"
    end if
end sub

function onKeyEvent(key as String, press as Boolean) as Boolean
    if not press then
        m.held.control = "stop"
        return false
    end if
    if m.failed then
        if key = "OK" then leave()
        return key <> "back"
    end if
    if key = "play" then
        pause()
    else if key = "replay" then
        jump(-10)
    else if key = "rewind" or key = "fastforward" or ((key = "left" or key = "right") and not m.buttons.isInFocusChain()) then
        m.by = 10
        if key = "rewind" or key = "fastforward" then m.by = 30
        if key = "rewind" or key = "left" then m.by = -m.by
        m.holds = 0
        m.held.control = "start"
        jump(m.by)
    else if key = "OK" then
        if m.offered <> "" then accept() else pause()
    else if key = "options" then
        if streams("Subtitle").count() > 0 then choose("subs")
    else if key = "down" and m.buttons.isInFocusChain() then
        if m.near.count() > 1 then choose("episodes")
    else if key = "down" then
        show()
        if m.buttons.list <> invalid then
            if m.buttons.list.count() > 0 then m.buttons.setFocus(true)
        end if
    else if key = "up" then
        m.top.setFocus(true)
        show()
    else if key = "back" then
        if m.offered <> "" then
            m.no[m.offered] = true
        else if m.target <> invalid then
            m.landing.control = "stop"
            m.target = invalid
            show()
        else if m.info.visible and m.video.state = "playing" then
            hide()
        else
            return false
        end if
    end if
    return true
end function
