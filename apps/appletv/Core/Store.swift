import Foundation
import Observation

/// What stays when the app is closed. The token is kept apart from the rest, where only this app can read it.
@MainActor protocol Keeper: AnyObject {
    subscript(_ k: String) -> String { get set }
    var token: String { get set }
}

/// Where the app stands: which Home, who watches, what plays. Nothing in here knows of a screen.
@MainActor @Observable final class Store {
    enum Phase: Equatable { case starting, lost, find, join, people, inside, over }
    enum Playing: Identifiable, Equatable {
        case film(Item, from: Double?), channel(Channel, group: String, at: Int)
        var id: String { switch self { case .film(let i, _): i.id; case .channel(let c, _, _): c.id } }
    }
    private(set) var phase = Phase.starting
    private(set) var home: Home?
    private(set) var people: [Person] = []
    private(set) var person: Person?
    /// Grows when films came or went, or somebody stopped watching: the lists are read again.
    private(set) var news = 0
    private(set) var hasLive = false
    /// A sentence for the page that comes next, such as why one is signed out.
    private(set) var note = ""
    /// The last minutes of the day, said in the player.
    private(set) var minutes: Int?
    var playing: Playing? { didSet { if playing == nil, oldValue != nil { watches(false) } } }

    let kept: any Keeper
    let device: Device
    @ObservationIgnored private var line: Task<Void, Never>?
    @ObservationIgnored private var count: Task<Void, Never>?
    @ObservationIgnored private var rev = 0

    init(_ kept: any Keeper) {
        self.kept = kept
        if kept["device"].isEmpty { kept["device"] = Proof.random(8) }
        device = Device(id: kept["device"])
    }
    var homeName: String { kept["name"] }

    // ---- finding the way to Home

    func start() async {
        phase = .starting
        guard !kept.token.isEmpty, let at = Address(typed: kept["at"]) else { phase = .find; return }
        if let h = await reach(at) { home = h; kept["at"] = h.at.text; await enter() } else if phase == .starting { phase = .lost }
    }
    /// The address that was good last, the others Home told of, and then every one in this network: the router may have given Home a new one.
    private func reach(_ last: Address) async -> Home? {
        let token = kept.token, id = kept["home"]
        func proven(_ at: Address) async -> Home? { (try? await Home(at: at).proves(token, id: id)) == true ? Home(at: at, token: token) : nil }
        var l = [last]
        for a in kept["places"].split(separator: " ").compactMap({ Address(typed: String($0)) }) where !l.contains(a) { l.append(a) }
        for at in l { if let h = await proven(at) { return h } }
        for await f in Finder.look() where f.id == id { if let h = await proven(f.at) { return h } }
        return nil
    }
    func choose(_ at: Address) async throws {
        let h = try await Home(at: at).hello()
        // One inside the app of a phone or a TV keeps devices together, and that is all.
        guard h.library == true else { throw Trouble(code: 404, why: "library") }
        home = Home(at: at)
        (kept["at"], kept["home"], kept["name"]) = (at.text, h.id, h.name)
        phase = .join
    }
    /// Another Home than this one: what belonged to it goes.
    func leave() { forget(); home = nil; phase = .find }
    private func forget() {
        line?.cancel(); count?.cancel()
        kept.token = ""
        for k in ["who", "mine", "places"] { kept[k] = "" }
        home?.token = ""; people = []; person = nil; hasLive = false; playing = nil
    }

    // ---- coming in

    func joined(_ token: String, who: String = "") async {
        note = ""
        kept.token = token; kept["mine"] = who
        home?.token = token
        await enter()
    }
    /// Home let this Apple TV go.
    private func gone() {
        guard home?.token.isEmpty == false else { return }
        forget()
        note = "This Apple TV is no longer signed in."
        phase = .join
    }
    func signOut() async {
        try? await home?.letGo(device.id)
        forget()
        phase = .join
    }
    /// Every page tells what went wrong here; what is about the sign-in or the time is the same everywhere.
    @discardableResult
    func heard(_ e: any Error) -> Trouble? {
        if e is CancellationError { return nil }
        let t = Trouble.of(e)
        if t.code == 401 { gone(); return nil }
        if t.why == "time" { dayOver(); return nil }
        return t
    }
    func enter() async {
        guard let home else { return }
        do { (people, rev) = try await home.people() } catch {
            if heard(error) != nil { phase = .lost }
            return
        }
        note = ""
        // Somebody signed in here with their password: it is theirs, without the PIN.
        if let p = people.first(where: { $0.id == kept["mine"] }) { return ready(p) }
        if people.isEmpty { return ready(Person(id: "0", name: "", face: "", color: "", admin: true)) }
        if people.count == 1, people[0].pin == nil { return ready(people[0]) }
        phase = .people
    }
    func someoneElse() { playing = nil; phase = people.count > 1 || people.first?.pin != nil ? .people : .inside }
    func ready(_ p: Person) {
        person = p; kept["who"] = p.id; home?.who = p.id
        hasLive = false; minutes = nil; news += 1
        phase = .inside
        watches(false); listen(); look()
    }

    // ---- while it is open

    /// A place or a heart is another one now.
    func changed() { news += 1 }
    /// Whether there are channels for whoever watches.
    private func look() {
        guard let home else { return }
        Task { if let g = try? await home.live(), home.who == self.home?.who { hasLive = g.count > 0 } }
    }
    private func listen() {
        line?.cancel()
        guard let home else { return }
        line = Task { [weak self] in
            var since = self?.rev ?? 0, library = 0, places = ""
            while !Task.isCancelled {
                do {
                    let n = try await home.wait(since: since, library: library, places: places)
                    guard let self, !Task.isCancelled else { return }
                    if let l = n.addresses { places = n.at ?? ""; kept["places"] = l.map(\.at).joined(separator: " ") }
                    if library > 0, let l = n.library, l != library { news += 1 }
                    if n.rev != since { look() }
                    (since, library) = (n.rev, n.library ?? library)
                    try? await Task.sleep(for: .seconds(1.5))
                } catch {
                    self?.heard(error)
                    try? await Task.sleep(for: .seconds(10))
                }
            }
        }
    }
    /// Whether something is watched, now and every ten seconds: Home counts the minutes of the day.
    func watches(_ on: Bool) {
        count?.cancel()
        guard let home, !home.token.isEmpty else { return }
        count = Task { [weak self] in
            repeat {
                if let left = try? await home.time(plays: on), !Task.isCancelled, let self {
                    minutes = left > 0 && left <= 300 ? Int((left / 60).rounded(.up)) : nil
                    if left <= 0, playing != nil { dayOver() }
                }
                try? await Task.sleep(for: .seconds(10))
            } while on && !Task.isCancelled
        }
    }
    private func dayOver() { playing = nil; phase = .over }
    /// 30 minutes more, after the PIN of the admin.
    func more() async {
        do { _ = try await home?.time(more: 30); phase = .inside } catch { heard(error) }
    }
    var admin: Person? { people.first(where: \.admin) ?? people.first }
}
