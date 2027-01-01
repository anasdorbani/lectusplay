' What this Roku plays, as Home wants to know it: asked of the Roku itself, not of a list of models.
' `way` grows each time it could not play what it got: 1 no file as it is, 2 only what every Roku plays.

function profileOf(way as Integer) as Object
    d = createObject("roDeviceInfo")
    hevc = canShow(d, "hevc") and way < 2
    pictures = "h264"
    if hevc then pictures = pictures + ",hevc"
    files = pictures
    if canShow(d, "vp9") then files = files + ",vp9"
    if canShow(d, "av1") then files = files + ",av1"
    sounds = "aac"
    for each x in ["ac3", "eac3"]
        if canHear(d, x, 6) then sounds = sounds + "," + x
    end for
    high = 1080
    if left(d.getVideoMode(), 4) = "2160" and way < 2 then high = 2160
    size = [line("Width", int(high * 16 / 9)), line("Height", high)]
    ranges = "SDR"
    shows = d.getDisplayProperties()
    if shows <> invalid then
        if shows.hdr10 <> invalid then
            if shows.hdr10 = true then ranges = "SDR|HDR10|HDR10Plus|HLG|DOVIWithHDR10"
        end if
    end if
    direct = []
    if way = 0 then
        direct.push({ "Type": "Video", "Container": "mkv", "VideoCodec": files, "AudioCodec": sounds + ",mp3" })
        direct.push({ "Type": "Video", "Container": "mp4,m4v,mov", "VideoCodec": files, "AudioCodec": sounds + ",mp3" })
    end if
    pieces = { "Type": "Video", "Container": "mp4", "Protocol": "hls", "VideoCodec": pictures, "AudioCodec": sounds, "Context": "Streaming" }
    bits = 40000000
    level = 51
    if way > 1 then
        pieces["Container"] = "ts"
        pieces["AudioCodec"] = "aac"
        bits = 12000000
        level = 41
    end if
    limits = []
    limits.push({ "Type": "Video", "Codec": "h264", "Conditions": both(size, [line("VideoLevel", level), line("VideoBitDepth", 8)]) })
    for each x in ["hevc", "vp9", "av1"]
        limits.push({ "Type": "Video", "Codec": x, "Conditions": both(size, [line("VideoBitDepth", 10), { "Condition": "EqualsAny", "Property": "VideoRangeType", "Value": ranges, "IsRequired": false }]) })
    end for
    ' Another sound of a movie is given by Home, as the only one.
    limits.push({ "Type": "VideoAudio", "Conditions": [line("AudioChannels", 6), { "Condition": "Equals", "Property": "IsSecondaryAudio", "Value": "false", "IsRequired": false }] })
    if way > 1 or not canHear(d, "aac", 6) then limits.push({ "Type": "VideoAudio", "Codec": "aac", "Conditions": [line("AudioChannels", 2)] })
    return { "MaxStreamingBitrate": bits, "DirectPlayProfiles": direct, "TranscodingProfiles": [pieces], "CodecProfiles": limits, "SubtitleProfiles": [{ "Format": "srt", "Method": "External" }] }
end function

function both(a as Object, b as Object) as Object
    l = []
    l.append(a)
    l.append(b)
    return l
end function

function line(what as String, most as Integer) as Object
    return { "Condition": "LessThanEqual", "Property": what, "Value": most.toStr(), "IsRequired": false }
end function

function canShow(d as Object, codec as String) as Boolean
    r = d.canDecodeVideo({ "Codec": codec })
    if r = invalid then return false
    return r.result = true
end function

function canHear(d as Object, codec as String, channels as Integer) as Boolean
    r = d.canDecodeAudio({ "Codec": codec, "ChCnt": channels })
    if r = invalid then return false
    return r.result = true
end function
