import Foundation

/// What Home answers (docs/library.md, "/media"). Everything may be missing but the id.
struct Item: Codable, Sendable, Hashable, Identifiable {
    var id: String
    var name, type, overview, officialRating, premiereDate: String?
    var productionYear, indexNumber, parentIndexNumber, childCount: Int?
    var communityRating: Double?
    var genres: [String]?
    var runTimeTicks: Double?
    var seriesId, seriesName, seasonId, seriesPrimaryImageTag: String?
    var userData: UserData?
    var imageTags: [String: String]?
    var backdropImageTags, parentBackdropImageTags: [String]?
    var parentBackdropItemId: String?
    var people: [Cast]?
    var mediaSources: [Source]?

    struct UserData: Codable, Sendable, Hashable { var playbackPositionTicks: Double?; var played, isFavorite: Bool? }
    struct Cast: Codable, Sendable, Hashable { var name, type: String? }
}
struct Source: Codable, Sendable, Hashable, Identifiable {
    var id: String
    var name, transcodingUrl: String?
    var supportsDirectPlay: Bool?
    var runTimeTicks: Double?
    var defaultAudioStreamIndex: Int?
    var mediaStreams: [Track]?
    var lectusWhy: [String]?
    var lectusCannot: String?

    func tracks(_ type: String) -> [Track] { (mediaStreams ?? []).filter { $0.type == type } }
}
struct Track: Codable, Sendable, Hashable {
    var type, language, title: String?
    var index: Int
    var channels: Int?
    var isForced, isHearingImpaired, isTextSubtitleStream: Bool?
}
struct Many<T: Codable & Sendable>: Codable, Sendable { var items: [T]; var totalRecordCount: Int? }
struct Part: Codable, Sendable { var type: String?; var startTicks, endTicks: Double? }

struct Person: Sendable, Hashable, Identifiable {
    var id: String
    var name, face, color: String
    var admin: Bool
    var pin: (salt: String, hash: String)? { salt.isEmpty ? nil : (salt, hash) }
    var salt = "", hash = ""
}

/// Live TV, put together by Home (docs/home.md, "Channels ready made"). Times are in milliseconds.
struct Groups: Codable, Sendable { var count: Int; var groups: [ChannelGroup]; var last: String? }
struct ChannelGroup: Codable, Sendable, Hashable, Identifiable { var id, name: String; var count: Int; var own: Bool? }
struct Channels: Codable, Sendable { var group: String; var count, from: Int; var channels: [Channel] }
struct Channel: Codable, Sendable, Hashable, Identifiable {
    var id, name: String
    var number: Int?
    var picture: String?
    var heart: Bool?
    var now, next: Programme?
}
struct Programme: Codable, Sendable, Hashable {
    var name: String
    var about: String?
    var start, stop: Double

    var part: Double { min(1, max(0, (Date.now.timeIntervalSince1970 * 1000 - start) / max(1, stop - start))) }
    var times: String { "\(Self.clock(start)) to \(Self.clock(stop))" }
    static func clock(_ ms: Double) -> String { Date(timeIntervalSince1970: ms / 1000).formatted(date: .omitted, time: .shortened) }
}

// ---- a title in words

let ticks = 10_000_000.0
extension Item {
    var isShow: Bool { type == "Series" }
    var isEpisode: Bool { type == "Episode" }
    var long: Double { (runTimeTicks ?? 0) / ticks }
    var reached: Double { (userData?.playbackPositionTicks ?? 0) / ticks }
    var seen: Bool { userData?.played == true }
    var loved: Bool { userData?.isFavorite == true }
    var part: Double { long > 0 ? min(1, reached / long) : 0 }
    var title: String { (isEpisode ? seriesName : nil) ?? name ?? "" }
    /// S2 E7
    var number: String { indexNumber.map { e in (parentIndexNumber.map { "S\($0) " } ?? "") + "E\(e)" } ?? "" }
    /// 45 min left
    var left: String { Words.long(max(60, long - reached)) + " left" }
    /// 2026, adventure, 1 h 48 min
    var facts: String {
        var l: [String] = []
        if isEpisode {
            if let n = indexNumber { l.append("Season \(parentIndexNumber ?? 1), episode \(n)") }
            l.append(Words.day(premiereDate))
        } else {
            if let y = productionYear { l.append(String(y)) }
            if let g = genres?.first { l.append(g.lowercased()) }
        }
        if isShow { if let n = childCount, n > 0 { l.append(n == 1 ? "1 season" : "\(n) seasons") } } else if long > 0 { l.append(Words.long(long)) }
        return l.filter { !$0.isEmpty }.joined(separator: ", ")
    }
}
enum Words {
    /// 1 h 48 min
    static func long(_ seconds: Double) -> String {
        let m = max(1, Int((seconds / 60).rounded())), h = m / 60
        return h == 0 ? "\(m) min" : "\(h) h" + (m % 60 > 0 ? " \(m % 60) min" : "")
    }
    /// 7 Nov 2026, of the day as Home writes it.
    static func day(_ t: String?) -> String {
        let p = (t ?? "").prefix(10).split(separator: "-").compactMap { Int($0) }
        guard p.count == 3, (1...12).contains(p[1]) else { return "" }
        return "\(p[2]) \(["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][p[1] - 1]) \(p[0])"
    }
    static func language(_ code: String?) -> String {
        let c = (code ?? "").lowercased().split(separator: "-").first.map(String.init) ?? ""
        return c.isEmpty || c == "und" ? "" : Locale(identifier: "en").localizedString(forLanguageCode: c) ?? c.uppercased()
    }
    /// A sound or subtitles: "French, 5.1", "English, for hard of hearing".
    static func track(_ s: Track, _ n: Int) -> String {
        let name = language(s.language), title = s.title ?? ""
        var l = [name.isEmpty ? (title.isEmpty ? "Number \(n + 1)" : title) : name]
        if !title.isEmpty, title != l[0], !title.lowercased().contains(l[0].lowercased()) { l.append(title) }
        if let c = s.channels, c > 2 { l.append("\(c - 1).1") }
        if s.isHearingImpaired == true { l.append("for hard of hearing") }
        if s.isForced == true { l.append("only for other languages") }
        return l.joined(separator: ", ")
    }
}
