import Foundation

/// What went wrong: the status of Home and its word for it. 0 is no answer at all.
struct Trouble: Error, Equatable {
    var code = 0, why = "", wait = 0
    /// In words, with what to do.
    var words: String {
        switch (code, why) {
        case (0, _): "Home does not answer. Is it switched on?"
        case (404, _): "This is no longer here."
        case (429, _): wait > 0 ? "Too many tries. Wait \(Words.long(Double(wait))), then try again." : "Too many tries. Wait a moment, then try again."
        case (403, "limit"): "This is not for you."
        default: "Home could not do this. Try again."
        }
    }
    static func of(_ e: any Error) -> Trouble { e as? Trouble ?? Trouble() }
}
struct Hello: Codable, Sendable { var app, id, name: String; var new, logins, library: Bool?; var addresses: [Place]?; struct Place: Codable, Sendable { var at: String } }
struct Question: Codable, Sendable, Equatable { var ask, secret, match: String; var at: String? }
struct Device: Sendable {
    var id: String, name = "Apple TV"
    var json: Json { ["id": .text(id), "name": .text(name), "kind": "tv"] }
}

/// One LectusPlay Home and all that this app asks it (docs/home.md, docs/library.md).
struct Home: Sendable {
    var at: Address
    var token = ""
    /// Whoever watches.
    var who = ""

    private static let net: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.httpMaximumConnectionsPerHost = 12
        c.timeoutIntervalForResource = 180
        return URLSession(configuration: c)
    }()
    private static func safe(_ t: String) -> String { t.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(.init(charactersIn: "-._~"))) ?? "" }
    private static func query(_ q: [String: String]) -> String { q.isEmpty ? "" : "?" + q.sorted { $0.key < $1.key }.map { "\($0.key)=\(safe($0.value))" }.joined(separator: "&") }

    // ---- asking

    @discardableResult
    func ask(_ method: String = "GET", _ path: String, _ q: [String: String] = [:], body: Json? = nil, wait: TimeInterval = 15) async throws -> Data {
        guard let url = URL(string: at.base + path + Self.query(q)) else { throw Trouble() }
        var r = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: wait)
        r.httpMethod = method
        if !token.isEmpty { r.setValue("Bearer " + token, forHTTPHeaderField: "Authorization") }
        if let body { r.httpBody = try JSONEncoder().encode(body); r.setValue("application/json", forHTTPHeaderField: "Content-Type") }
        let data: Data, head: URLResponse
        do { (data, head) = try await Self.net.data(for: r) } catch {
            if Task.isCancelled { throw CancellationError() }
            throw Trouble()
        }
        let code = (head as? HTTPURLResponse)?.statusCode ?? 0
        if (200..<300).contains(code) { return data }
        let j = try? JSONDecoder().decode(Json.self, from: data)
        var t = Trouble(code: code, why: j?["why"].text ?? "")
        if case .number(let n) = j?["wait"] { t.wait = Int(n) }
        throw t
    }
    func get<T: Decodable>(_ method: String = "GET", _ path: String, _ q: [String: String] = [:], body: Json? = nil, wait: TimeInterval = 15) async throws -> T {
        try Self.read(T.self, try await ask(method, path, q, body: body, wait: wait))
    }
    private static func read<T: Decodable>(_ type: T.Type, _ data: Data) throws -> T {
        let d = JSONDecoder()
        // "RunTimeTicks" is `runTimeTicks` here; what /v1 says is small already.
        d.keyDecodingStrategy = .custom { k in Key(stringValue: k.last!.stringValue.prefix(1).lowercased() + k.last!.stringValue.dropFirst()) }
        do { return try d.decode(type, from: data) } catch { throw Trouble(code: 500, why: "answer") }
    }
    private struct Key: CodingKey {
        var stringValue: String
        var intValue: Int? { nil }
        init(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { nil }
    }

    // ---- coming in

    func hello(wait: TimeInterval = 4) async throws -> Hello {
        let h: Hello = try await get("GET", "/v1/hello", wait: wait)
        guard h.app == "lectusplay-home" else { throw Trouble(code: 404, why: "home") }
        return h
    }
    func question(_ d: Device) async throws -> Question { try await get("POST", "/v1/ask", body: ["device": d.json]) }
    /// Waits up to 25 seconds: "wait", "yes" with the token, "no" or "old".
    func answer(_ q: Question) async throws -> (state: String, token: String) {
        let j: Json = try await plain("GET", "/v1/ask/\(q.ask)", ["secret": q.secret], wait: 40)
        return (j["state"].text, j["token"].text)
    }
    func join(code: String, _ d: Device) async throws -> String { try await plain("POST", "/v1/join", body: ["code": .text(code), "device": d.json])["token"].text }
    /// The password stays on this Apple TV; only a proof of it is sent.
    func login(name: String, password: String, _ d: Device) async throws -> (token: String, who: String) {
        struct Begun: Codable { var nonce, salt: String; var rounds: Int }
        let b: Begun = try await get("POST", "/v1/login", body: ["name": .text(name)])
        // A stranger could ask for so many that the Apple TV stands still, or for so few that the proof tells the password.
        guard (10_000...2_000_000).contains(b.rounds) else { throw Trouble(code: 500, why: "rounds") }
        let proof = await Task.detached { Proof.login(password: password, salt: b.salt, rounds: b.rounds, nonce: b.nonce, device: d.id) }.value
        let j: Json = try await plain("POST", "/v1/login/\(b.nonce)", body: ["proof": .text(proof), "device": d.json])
        return (j["token"].text, j["who"].text)
    }
    /// Whether this address really is the Home that `token` belongs to. Nothing with the token is sent before.
    func proves(_ token: String, id: String) async throws -> Bool {
        var stranger = self
        stranger.token = ""
        let nonce = Proof.random(16), p = Proof.home(token: token, nonce: nonce, at: at.text, id: id)
        let j = try await stranger.plain("POST", "/v1/prove", body: ["nonce": .text(nonce), "at": .text(at.text), "who": .text(p.who)], wait: 5)
        return j["proof"].text == p.proof
    }
    func letGo(_ device: String) async throws { try await ask("DELETE", "/v1/devices/\(device)") }
    /// With the keys as they are.
    private func plain(_ method: String, _ path: String, _ q: [String: String] = [:], body: Json? = nil, wait: TimeInterval = 15) async throws -> Json {
        try JSONDecoder().decode(Json.self, from: try await ask(method, path, q, body: body, wait: wait))
    }

    /// Everybody here, with their PINs. Home gives the records in parts. Also where the records are by now.
    func people() async throws -> (people: [Person], rev: Int) {
        struct Records: Codable { var rev: Int; var more: Bool?; var set: [Record] }
        struct Record: Codable { var k: String; var v: Json? }
        var all: [String: Json] = [:], pins: [String: Json] = [:], since = 0
        while true {
            let r = try JSONDecoder().decode(Records.self, from: try await ask("POST", "/v1/sync", body: ["since": .number(Double(since)), "set": []], wait: 30))
            for x in r.set {
                let k = x.k.split(separator: "|").map(String.init)
                if k.count == 2, k[0] == "person" { all[k[1]] = x.v } else if k.count == 2, k[0] == "pin" { pins[k[1]] = x.v }
            }
            let on = r.more == true && r.rev > since
            since = r.rev
            if !on { break }
        }
        let l = all.filter { $0.value != .none }.sorted { (Int($0.key) ?? 0) < (Int($1.key) ?? 0) }.map { who, v in
            let pin = pins[who] ?? .none
            return Person(id: who, name: v["name"].text, face: v["face"].text, color: v["color"].text, admin: v["admin"].yes, salt: pin["salt"].text, hash: pin["hash"].text)
        }
        return (l, since)
    }
    struct News: Codable, Sendable { var rev: Int; var library: Int?; var addresses: [Hello.Place]?; var at: String? }
    /// Until something is new, 25 seconds at most.
    func wait(since: Int, library: Int, places: String) async throws -> News { try await get("GET", "/v1/wait", ["since": "\(since)", "library": "\(library)", "at": places], wait: 60) }

    // ---- the library

    private func mine(_ q: [String: String]) -> [String: String] { q.merging(["userId": who]) { $1 } }
    func list(_ path: String, _ q: [String: String] = [:]) async throws -> [Item] {
        let data = try await ask("GET", "/media" + path, mine(q))
        if let m = try? Self.read(Many<Item>.self, data) { return m.items }
        return try Self.read([Item].self, data)
    }
    func page(_ q: [String: String], from: Int, most: Int = 60) async throws -> Many<Item> {
        try await get("GET", "/media/Items", mine(q.merging(["startIndex": "\(from)", "limit": "\(most)", "fields": Self.fields, "recursive": "true"]) { a, _ in a }))
    }
    static let fields = "Overview,Genres,ChildCount"
    func item(_ id: String) async throws -> Item { try await get("GET", "/media/Items/\(id)", mine([:])) }
    /// The episode that comes next in a show, or its first one.
    func next(of show: String) async throws -> Item? {
        if let e = try await list("/Shows/NextUp", ["seriesId": show, "enableResumable": "true", "limit": "1", "fields": "Overview"]).first { return e }
        return try await list("/Shows/\(show)/Episodes", ["limit": "1", "fields": "Overview"]).first
    }
    func love(_ id: String, _ on: Bool) async throws { try await ask(on ? "POST" : "DELETE", "/media/UserFavoriteItems/\(id)", mine([:])) }
    func seen(_ id: String, _ on: Bool) async throws { try await ask(on ? "POST" : "DELETE", "/media/UserPlayedItems/\(id)", mine([:])) }

    // ---- pictures: their tag is enough, no token is in the address

    func picture(_ id: String?, _ kind: String, _ tag: String?, _ wide: Int) -> URL? {
        guard let id, let tag else { return nil }
        return URL(string: "\(at.base)/media/Items/\(id)/Images/\(kind)?tag=\(Self.safe(tag))&maxWidth=\(wide)")
    }
    func poster(_ i: Item, _ wide: Int = 400) -> URL? {
        if i.isEpisode, let t = i.seriesPrimaryImageTag { return picture(i.seriesId, "Primary", t, wide) }
        return picture(i.id, "Primary", i.imageTags?["Primary"], wide)
    }
    func backdrop(_ i: Item, _ wide: Int = 1920) -> URL? { picture(i.id, "Backdrop/0", i.backdropImageTags?.first, wide) ?? picture(i.parentBackdropItemId, "Backdrop/0", i.parentBackdropImageTags?.first, wide) }
    func still(_ i: Item, _ wide: Int = 640) -> URL? { picture(i.id, "Primary", i.imageTags?["Primary"], wide) ?? picture(i.id, "Thumb", i.imageTags?["Thumb"], wide) ?? backdrop(i, wide) }
    func logo(_ i: Item) -> URL? { picture(i.id, "Logo", i.imageTags?["Logo"], 800) }
    func picture(_ c: Channel) -> URL? { c.picture.flatMap { $0.isEmpty ? nil : URL(string: "\(at.base)\($0)?ApiKey=\(Self.safe(token))") } }

    // ---- playing

    /// How somebody wants a film: which file, which sound, which subtitles; nil is what comes by itself.
    struct Choice: Sendable, Equatable { var source: String?; var sound, words: Int? }
    struct Plays: Sendable { var url: URL; var source: Source; var session: String; var direct: Bool }
    /// Asks how to play it. `step` grows each time the player could not play what it got (Screen.profile).
    func plays(_ id: String, _ c: Choice, from: Double, step: Int, screen: Screen) async throws -> Plays {
        struct Info: Codable { var mediaSources: [Source]; var playSessionId: String? }
        // Subtitles come inside the list of pieces, so a film with them is never played as a file.
        let asItIs = step == 0 && c.words == nil
        var body: [String: Json] = ["UserId": .text(who), "DeviceProfile": screen.profile(step), "StartTimeTicks": .number((from * ticks).rounded()), "EnableDirectPlay": .yes(asItIs), "EnableDirectStream": .yes(asItIs)]
        if let s = c.source { body["MediaSourceId"] = .text(s) }
        if let n = c.sound { body["AudioStreamIndex"] = .number(Double(n)) }
        if let n = c.words { body["SubtitleStreamIndex"] = .number(Double(n)) }
        let r: Info = try await get("POST", "/media/Items/\(id)/PlaybackInfo", mine([:]), body: .map(body), wait: 30)
        guard let s = r.mediaSources.first else { throw Trouble(code: 404) }
        let direct = s.supportsDirectPlay == true
        let way: String
        if direct { way = "/media/Videos/\(id)/stream" + Self.query(mine(["static": "true", "mediaSourceId": s.id, "ApiKey": token])) }
        else if let t = s.transcodingUrl { way = "/media" + t + (t.lowercased().contains("userid=") ? "" : "&userId=\(who)") }
        else { throw Trouble(code: 415, why: ((s.lectusWhy?.first).map { $0.replacing(/^The device/, with: "This Apple TV") } ?? "This Apple TV cannot play this as it is.") + " " + (s.lectusCannot ?? "Home cannot change it.")) }
        guard let url = URL(string: at.base + way) else { throw Trouble() }
        return Plays(url: url, source: s, session: r.playSessionId ?? "", direct: direct)
    }
    /// `what`: "" at the start, "/Progress", or "/Stopped", with which Home stops changing it.
    func said(_ what: String, _ id: String, _ p: Plays, at s: Double, paused: Bool) async throws {
        try await ask("POST", "/media/Sessions/Playing" + what, mine([:]), body: ["ItemId": .text(id), "MediaSourceId": .text(p.source.id), "PlaySessionId": .text(p.session), "PositionTicks": .number((s * ticks).rounded()), "IsPaused": .yes(paused), "PlayMethod": p.direct ? "DirectPlay" : "Transcode"])
    }
    /// Where it is, for Continue on every device.
    func keep(_ id: String, at s: Double) async throws { try await ask("POST", "/media/UserItems/\(id)/UserData", mine([:]), body: ["PlaybackPositionTicks": .number((s * ticks).rounded())]) }
    func parts(_ id: String) async throws -> [Part] {
        let l: Many<Part> = try await get("GET", "/media/MediaSegments/\(id)", mine([:]))
        return l.items
    }

    // ---- live TV

    /// The first call ever waits until Home has fetched the channels.
    func live() async throws -> Groups { try await get("GET", "/v1/live", mine([:]), wait: 120) }
    func channels(_ group: String, from: Int) async throws -> Channels { try await get("GET", "/v1/live/channels", mine(["group": group, "from": "\(from)", "most": "60"]), wait: 60) }
    func heart(_ c: String, _ on: Bool) async throws { try await ask("POST", "/v1/live/heart", mine([:]), body: ["id": .text(c), "on": .yes(on)]) }
    func last(_ c: String) async throws { try await ask("POST", "/v1/live/last", mine([:]), body: ["id": .text(c)]) }
    /// A channel plays by a ticket, as the player sends no token.
    func ticket(_ c: String, screen: Screen) async throws -> (url: URL, id: String) {
        guard let cut = c.range(of: ":0:") else { throw Trouble(code: 404) }
        struct Tickets: Codable { var items: [One]; struct One: Codable { var url: String } }
        let t: Tickets = try await get("POST", "/v1/tickets", body: ["own": true, "who": .text(who), "items": [["sid": .text(String(c[..<cut.lowerBound])), "kind": 0, "id": .text(String(c[cut.upperBound...]))]], "profile": screen.profile(2), "mimes": ["application/vnd.apple.mpegurl"], "stream": false], wait: 40)
        guard let path = t.items.first?.url, let url = URL(string: at.base + path), let id = path.components(separatedBy: "/s/").last?.split(separator: "/").first else { throw Trouble(code: 404) }
        return (url, String(id))
    }
    func end(ticket: String) async throws { try await ask("DELETE", "/v1/tickets/\(ticket)") }
    /// For who looks after Home; an empty one is the end.
    func playing(_ c: Channel?) async throws {
        try await ask("POST", "/v1/playing", body: c.map { ["name": .text($0.name), "sub": .text($0.now?.name ?? ""), "live": true, "at": 0, "length": 0, "paused": false, "way": "direct", "who": .text(who)] } ?? [:])
    }

    // ---- the daily minutes and the evening

    /// The seconds left for whoever watches, nil when nothing ends it. Home counts.
    func time(plays: Bool) async throws -> Double? { try await time(["plays": .yes(plays)]) }
    func time(more minutes: Int) async throws -> Double? { try await time(["more": .number(Double(minutes))]) }
    private func time(_ body: Json) async throws -> Double? { if case .number(let n) = try await plain("POST", "/v1/time", ["who": who], body: body)["left"] { n } else { nil } }
}
