/// What this Apple TV plays, in the words of Home (docs/library.md, "Converting").
struct Screen: Sendable {
    /// The TV shows more than the usual range of light. A list with only HDR does not play on one that cannot.
    var hdr = false
    /// An Apple TV with 4K.
    var large = true

    /// `step` 0: files it knows as they are, all else in pieces with as little changed as possible. 1: no files. 2: only what every TV plays.
    func profile(_ step: Int) -> Json {
        let few = step > 1, high = few || !large ? 1080 : 2160
        func line(_ property: String, _ value: String, _ how: String = "LessThanEqual") -> Json { ["Condition": .text(how), "Property": .text(property), "Value": .text(value), "IsRequired": false] }
        func limits(_ codec: String, _ more: [Json]) -> Json { ["Type": "Video", "Codec": .text(codec), "Conditions": .list([line("Width", "\((high * 16 + 8) / 9)"), line("Height", "\(high)")] + more)] }
        let ranges = line("VideoRangeType", hdr ? "SDR|HDR10|HDR10Plus|HLG|DOVIWithHDR10" : "SDR", "EqualsAny")
        return [
            "MaxStreamingBitrate": .number(few ? 12e6 : 80e6),
            "DirectPlayProfiles": step > 0 ? [] : [["Type": "Video", "Container": "mp4,m4v,mov", "VideoCodec": "h264,hevc", "AudioCodec": "aac,ac3,eac3,mp3,alac"]],
            "TranscodingProfiles": [["Type": "Video", "Container": few ? "ts" : "mp4", "Protocol": "hls", "VideoCodec": few ? "h264" : "h264,hevc", "AudioCodec": few ? "aac" : "aac,ac3,eac3", "Context": "Streaming"]],
            "CodecProfiles": [
                limits("h264", [line("VideoLevel", few ? "41" : "52"), line("VideoBitDepth", "8")]),
                limits("hevc", [line("VideoLevel", "153"), line("VideoBitDepth", "10"), ranges, line("VideoCodecTag", "hvc1|dvh1", "EqualsAny")]),
                // Another sound than the first: Home gives it as the only one.
                ["Type": "VideoAudio", "Conditions": [line("AudioChannels", few ? "2" : "8"), line("IsSecondaryAudio", "false", "Equals")]],
            ],
            "SubtitleProfiles": [["Format": "vtt", "Method": "Hls"]],
        ]
    }
}
