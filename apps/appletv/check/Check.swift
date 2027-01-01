// Tries all of Core against a real LectusPlay Home, on a Mac:
//   swiftc -swift-version 6 -parse-as-library apps/appletv/Core/*.swift apps/appletv/check/Check.swift -o check
//   ./check ADDRESS NAME PASSWORD CODE [ALLOW-TOKEN]
// ALLOW-TOKEN is the token of a device that may let others in: then the question with the QR code is tried, too.
// The Home needs a film with English subtitles and two sounds, and a show with two episodes. Never use the one of a household: places and hearts are changed.
import AVFoundation
import Foundation

@MainActor final class Memory: Keeper {
    var all: [String: String] = [:], token = ""
    subscript(_ k: String) -> String { get { all[k] ?? "" } set { all[k] = newValue } }
}
func sure(_ yes: Bool, _ what: String, line: Int = #line) { guard yes else { print("FAILED, line \(line): \(what)"); exit(1) }; print("  \(what)") }
func status(_ u: URL) async -> (Int, Data) {
    guard let (d, r) = try? await URLSession.shared.data(from: u) else { return (0, Data()) }
    return ((r as? HTTPURLResponse)?.statusCode ?? 0, d)
}
@MainActor func until(_ seconds: Double = 20, _ yes: () async -> Bool) async -> Bool {
    let end = Date.now.addingTimeInterval(seconds)
    while Date.now < end { if await yes() { return true }; try? await Task.sleep(for: .milliseconds(300)) }
    return false
}
/// Plays it with the same player that an Apple TV has, without a picture, and says how far it came.
@MainActor func plays(_ url: URL, from: Double = 0) async -> Double {
    let item = AVPlayerItem(url: url), p = AVPlayer(playerItem: item)
    p.isMuted = true
    _ = await until(15) { item.status != .unknown }
    if item.status == .failed { print("    player: \(item.error.map { "\($0)" } ?? "")") ; return -1 }
    if from > 0 { await p.seek(to: CMTime(seconds: from, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) }
    p.play()
    _ = await until(15) { p.currentTime().seconds > from + 1 }
    return p.currentTime().seconds
}

@main struct Check {
    @MainActor static func main() async throws {
        let a = CommandLine.arguments
        guard a.count > 4, let at = Address(typed: a[1]) else { print("check ADDRESS NAME PASSWORD CODE [ALLOW-TOKEN]"); exit(2) }

        print("Addresses")
        for (typed, text) in [("192.168.1.20", "192.168.1.20:18333"), (" http://Nas.local:80/tv/ ", "nas.local:80"), ("https://Films.example.org/lectusplay/", "https://films.example.org/lectusplay"), ("https://films.example.org:443/tv/", "https://films.example.org")] { sure(Address(typed: typed)?.text == text, "\(typed) is \(text)") }
        sure(Address(typed: "two words") == nil && Address(typed: "ftp://x") == nil, "what is no address is none")

        print("Coming in")
        let store = Store(Memory())
        await store.start()
        sure(store.phase == .find, "without anything it looks for a Home")
        do { try await store.choose(Address(typed: "127.0.0.1:9")!); sure(false, "nobody there") } catch { sure(Trouble.of(error).words == "Home does not answer. Is it switched on?", "nobody there: \(Trouble.of(error).words)") }
        try await store.choose(at)
        sure(store.phase == .join && !store.homeName.isEmpty, "Home is called \(store.homeName)")
        let home = store.home!, d = store.device
        do { _ = try await home.login(name: a[2], password: "not it", d); sure(false, "a wrong password") } catch { sure(Trouble.of(error) == Trouble(code: 403, why: "login"), "a wrong password is refused") }
        do { _ = try await home.join(code: "000000", d); sure(false, "a wrong code") } catch { sure(Trouble.of(error).why == "code", "a wrong code is refused") }
        if a.count > 5 {
            let q = try await home.question(d)
            sure(q.match.count == 2, "the question has two digits and an address (\(q.at == nil ? "none" : "yes"))")
            async let waits = home.answer(q)
            var other = home
            other.token = a[5]
            try await other.ask("POST", "/v1/ask/\(q.ask)", body: ["ok": true])
            let w = try await waits
            sure(w.state == "yes" && w.token.count == 64, "let in by another device")
            await store.joined(w.token)
            sure(store.phase == .people && store.people.count > 1, "who is watching: \(store.people.map(\.name).joined(separator: ", "))")
            await store.signOut()
            sure(store.phase == .join && store.kept.token.isEmpty, "signed out")
            do { _ = try await { var h = home; h.token = w.token; return try await h.people() }(); sure(false, "the old token") } catch { sure(Trouble.of(error).code == 401, "its token is worth nothing now") }
        }
        await store.joined(try await home.join(code: a[4], d))
        sure(store.phase == .people, "joined with a code")
        if let p = store.people.first(where: { $0.pin != nil }), let pin = p.pin { sure(Proof.pin("1234", salt: pin.salt, hash: pin.hash) && !Proof.pin("1235", salt: pin.salt, hash: pin.hash), "the PIN of \(p.name)") } else { sure(false, "somebody has a PIN") }
        let l = try await home.login(name: a[2], password: a[3], d)
        await store.joined(l.token, who: l.who)
        sure(store.phase == .inside && store.person?.name == a[2], "signed in as \(a[2]) with a password, without the PIN")

        print("The same Home")
        sure(try await home.proves(l.token, id: store.kept["home"]), "it proves itself")
        sure(!(try await home.proves(l.token, id: "0123456789abcdef")), "another number is another Home")
        do { _ = try await home.proves(Proof.random(32), id: store.kept["home"]); sure(false, "a stranger") } catch { sure(Trouble.of(error).why == "who", "a token it does not know gets no proof") }
        sure(await until { !store.kept["places"].isEmpty }, "it told its addresses")
        let again = Store(store.kept)
        await again.start()
        sure(again.phase == .inside && again.person?.name == a[2], "opened again, it is inside at once")

        print("Rows")
        let h = store.home!
        var films: [Item] = []
        sure(await until(60) { films = (try? await h.page(["includeItemTypes": "Movie,Video", "sortBy": "SortName"], from: 0).items) ?? []; return !films.isEmpty && films.allSatisfy { $0.long > 0 } }, "movies")
        for f in films { print("    \(f.title): \(f.facts)") }
        let shows = try await h.page(["includeItemTypes": "Series", "sortBy": "SortName"], from: 0).items
        let new = try await h.list("/Items/Latest", ["includeItemTypes": "Movie", "limit": "30", "groupItems": "true", "fields": Home.fields])
        sure(!shows.isEmpty && !new.isEmpty, "shows, new movies")
        let found = try await h.page(["searchTerm": String(films[0].title.prefix(7)), "includeItemTypes": "Movie,Video,Series,Episode"], from: 0)
        sure(found.items.contains { $0.id == films[0].id }, "search finds \(films[0].title)")
        sure(try await h.page(["searchTerm": "no such thing + & ü", "includeItemTypes": "Movie"], from: 0).items.isEmpty, "and nothing for other words")

        print("Details")
        let film = try await { () -> Item? in for f in films { let i = try await h.item(f.id); if let s = i.mediaSources?.first, s.tracks("Audio").count > 1, !s.tracks("Subtitle").isEmpty { return i } }; return nil }()
        guard let film, let source = film.mediaSources?.first else { sure(false, "a film with two sounds and subtitles"); return }
        sure(film.overview?.isEmpty == false, "\(film.title): \(film.overview!)")
        for (n, s) in source.tracks("Audio").enumerated() { print("    sound: \(Words.track(s, n))") }
        for (n, s) in source.tracks("Subtitle").enumerated() { print("    subtitles: \(Words.track(s, n))") }
        for (name, u) in [("poster", h.poster(film)), ("backdrop", h.backdrop(film))] { guard let u else { sure(false, name); continue }; let r = await status(u); sure(r.0 == 200 && r.1.count > 500, "its \(name), without a token") }
        try await h.love(film.id, true)
        sure(try await h.item(film.id).loved, "on my list")
        sure(try await h.list("/Items", ["isFavorite": "true", "includeItemTypes": "Movie,Video,Series", "recursive": "true"]).contains { $0.id == film.id }, "and in its row")
        try await h.love(film.id, false)
        try await h.seen(film.id, true)
        sure(try await h.item(film.id).seen, "seen")
        try await h.seen(film.id, false)
        sure(!(try await h.item(film.id).seen), "and not seen")
        let seasons = try await h.list("/Shows/\(shows[0].id)/Seasons"), episodes = try await h.list("/Shows/\(shows[0].id)/Episodes", ["seasonId": seasons[0].id])
        sure(episodes.count > 1 && episodes[0].number == "S1 E1", "\(shows[0].title), \(seasons[0].name ?? ""): \(episodes.map { $0.number + " " + ($0.name ?? "") }.joined(separator: ", "))")
        for e in episodes { try await h.seen(e.id, false) }
        sure(try await h.next(of: shows[0].id)?.id == episodes[0].id, "its first episode is next")

        print("Playing")
        let screen = Screen()
        for step in 0...2 {
            let p = try await h.plays(film.id, .init(), from: 0, step: step, screen: screen), at = await plays(p.url)
            sure(at > 1, "step \(step): \(p.direct ? "the file" : "in pieces, " + (p.source.lectusWhy ?? []).joined(separator: " ")), plays to \(at)")
            try await h.said("", film.id, p, at: at, paused: false)
            try await h.said("/Stopped", film.id, p, at: at, paused: false)
        }
        for f in films where f.id != film.id {
            let p = try await h.plays(f.id, .init(), from: 0, step: 0, screen: screen), at = await plays(p.url)
            sure(at > 1, "\(f.title), \(p.direct ? "the file" : "in pieces"), plays to \(at)")
            try await h.said("/Stopped", f.id, p, at: at, paused: false)
        }
        let second = source.tracks("Audio")[1].index, words = source.tracks("Subtitle")[0].index
        let p = try await h.plays(film.id, .init(source: source.id, sound: second, words: words), from: 2, step: 0, screen: screen)
        sure(!p.direct && p.source.defaultAudioStreamIndex == second, "with the second sound")
        let list = String(decoding: await status(p.url).1, as: UTF8.self)
        sure(list.contains("TYPE=SUBTITLES"), "and with subtitles in the list of pieces")
        let asset = AVURLAsset(url: p.url), group = try await asset.loadMediaSelectionGroup(for: .legible)
        print("    the player names them: \(group?.options.map { "\($0.displayName), \($0.mediaType.rawValue), \($0.extendedLanguageTag ?? "no language")" } ?? [])")
        sure(group?.options.first != nil, "which the player finds")
        sure(await plays(p.url, from: 2) > 3, "and plays from the middle")
        try await h.said("/Progress", film.id, p, at: 3, paused: false)
        try await h.keep(film.id, at: min(film.long / 2, 60))
        try await h.said("/Stopped", film.id, p, at: 3, paused: false)
        let on = try await h.item(film.id)
        sure(abs(on.reached - min(film.long / 2, 60)) < 1, "its place is kept: \(on.left)")
        sure(try await h.list("/UserItems/Resume", ["includeItemTypes": "Movie,Video,Episode", "limit": "20"]).contains { $0.id == film.id }, "and it is under Continue")
        try await h.keep(episodes[0].id, at: episodes[0].long)
        sure(try await h.next(of: shows[0].id)?.id == episodes[1].id, "after the first episode comes the second")
        for f in films { print("    parts of \(f.title): \(try await h.parts(f.id).map { "\($0.type ?? "") \(($0.startTicks ?? 0) / ticks) to \(($0.endTicks ?? 0) / ticks)" })") }
        sure(try await h.time(plays: false) == nil, "no limit for \(a[2])")

        print("Live TV")
        let g = try await h.live()
        if g.count == 0 { print("  none here") } else {
            sure(g.groups.contains { $0.name == "News" }, g.groups.map { "\($0.name) \($0.count)" }.joined(separator: ", "))
            var c: [Channel] = []
            sure(await until(40) { c = (try? await h.channels("", from: 0).channels) ?? []; return c.contains { $0.now != nil } }, "what is on now")
            let one = c.first { $0.now != nil }!
            print("    \(one.number ?? 0) \(one.name): \(one.now!.name), \(one.now!.times), next \(one.next?.name ?? "")")
            try await h.heart(one.id, true)
            sure(try await h.channels("hearts", from: 0).channels.map(\.id) == [one.id], "a favourite")
            try await h.heart(one.id, false)
            let t = try await h.ticket(one.id, screen: screen), at = await plays(t.url)
            sure(at > 1, "\(one.name) plays to \(at)")
            try await h.last(one.id); try await h.playing(one); try await h.playing(nil)
            try await h.end(ticket: t.id)
            sure(await status(t.url).0 != 200, "and its ticket is over")
        }

        if a.count > 5, let child = store.people.first(where: { !$0.admin }) {
            print("The minutes of the day")
            var other = home
            other.token = a[5]
            func limit(_ minutes: Int) async throws { try await other.ask("POST", "/v1/sync", body: ["since": 0, "set": [["k": .text("limit|\(child.id)"), "t": .number((Date.now.timeIntervalSince1970 * 1000).rounded()), "v": ["minutes": .number(Double(minutes))]]]]) }
            try await limit(4)
            store.ready(child)
            store.playing = .film(films[0], from: nil); store.watches(true)
            sure(await until { store.minutes == 4 }, "\(child.name) has 4 minutes, and the player says so")
            // What is used up is a minute of the clock; here the limit goes down instead.
            store.playing = nil
            try await limit(1)
            store.playing = .film(films[0], from: nil); store.watches(true)
            sure(await until(100) { store.phase == .over } && store.playing == nil, "after a minute it ends: That’s it for today")
            do { _ = try await store.home!.plays(film.id, .init(), from: 0, step: 0, screen: screen); sure(false, "nothing more") } catch { sure(Trouble.of(error) == Trouble(code: 403, why: "time"), "and nothing more begins") }
            await store.more()
            sure(store.phase == .inside, "30 minutes more")
            _ = try await store.home!.plays(film.id, .init(), from: 0, step: 0, screen: screen)
            print("  and it plays again")
        }

        print("Away")
        try await h.letGo(d.id)
        sure(await until(40) { store.phase == .join }, "let go, it says: \(store.note)")
        print("All of it works.")
        exit(0)
    }
}
