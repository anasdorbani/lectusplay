import AVKit
import SwiftUI

/// What plays, on the whole screen, in the player of the system. Back leaves it.
struct PlayerCover: View {
    @Environment(Store.self) private var store
    let playing: Store.Playing
    @State private var player: (any Player)?
    @State private var told = 0

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if let w = player?.trouble { Notice(words: w, button: "Back") { store.playing = nil } }
            else if let player { Surface(controller: player.controller).ignoresSafeArea() }
        }
        .overlay(alignment: .topTrailing) {
            if let m = store.minutes, told != m { Label(m == 1 ? "1 minute left" : "\(m) minutes left", systemImage: "timer").font(.system(size: 28, weight: .semibold)).padding(.horizontal, 28).padding(.vertical, 14).background(.black.opacity(0.7), in: .capsule).padding(20).task(id: m) { try? await Task.sleep(for: .seconds(8)); if !Task.isCancelled { told = m } } }
        }
        .onAppear {
            guard player == nil else { return }
            switch playing {
            case .film(let i, let from): player = FilmPlayer(store, i, from: from)
            case .channel(let c, let g, let at): player = ChannelPlayer(store, c, group: g, at: at)
            }
        }
        .onDisappear { player?.end() }
    }
}
private struct Surface: UIViewControllerRepresentable {
    let controller: AVPlayerViewController
    func makeUIViewController(context: Context) -> AVPlayerViewController { controller }
    func updateUIViewController(_ c: AVPlayerViewController, context: Context) {}
}
@MainActor protocol Player: AnyObject {
    var controller: AVPlayerViewController { get }
    /// Why it does not play.
    var trouble: String? { get }
    func end()
}

extension Screen {
    /// What this Apple TV and the TV behind it can show.
    @MainActor static var here: Screen {
        var u = utsname()
        uname(&u)
        let model = withUnsafeBytes(of: &u.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        // Apple TV HD is the only one with this system that has no 4K.
        return Screen(hdr: AVPlayer.eligibleForHDRPlayback, large: model != "AppleTV5,3")
    }
}
/// What the player of the system shows over the picture.
func labels(_ title: String, _ under: String, _ about: String?) -> [AVMetadataItem] {
    [(AVMetadataIdentifier.commonIdentifierTitle, title), (.iTunesMetadataTrackSubTitle, under), (.commonIdentifierDescription, about ?? "")].filter { !$0.1.isEmpty }.map { label($0.0, $0.1 as NSString) }
}
func label(_ id: AVMetadataIdentifier, _ value: any NSCopying & NSObjectProtocol) -> AVMetadataItem {
    let m = AVMutableMetadataItem()
    m.identifier = id; m.value = value; m.extendedLanguageTag = "und"
    return m
}

// ---- films and episodes

@MainActor @Observable final class FilmPlayer: Player {
    let controller = AVPlayerViewController()
    private(set) var trouble: String?
    @ObservationIgnored private let store: Store
    @ObservationIgnored private let player = AVPlayer()
    @ObservationIgnored private var item: Item
    @ObservationIgnored private var plays: Home.Plays?
    @ObservationIgnored private var choice = Home.Choice()
    @ObservationIgnored private var near: [Item] = []
    @ObservationIgnored private var parts: [Part] = []
    /// Grows each time it could not be played: Home then changes more of it (Screen.profile).
    @ObservationIgnored private var step = 0
    /// Where to begin, until the player is ready.
    @ObservationIgnored private var goTo: Double?
    @ObservationIgnored private var was = false
    @ObservationIgnored private var beats = 0
    @ObservationIgnored private var offer = ""
    @ObservationIgnored private var asks: Task<Void, Never>?
    @ObservationIgnored private var beat: Task<Void, Never>?
    @ObservationIgnored private var ended: (any NSObjectProtocol)?
    private var home: Home? { store.home }

    init(_ store: Store, _ item: Item, from: Double?) {
        self.store = store; self.item = item
        controller.player = player
        controller.allowsPictureInPicturePlayback = false
        controller.appliesPreferredDisplayCriteriaAutomatically = true
        ended = NotificationCenter.default.addObserver(forName: AVPlayerItem.didPlayToEndTimeNotification, object: nil, queue: .main) { [weak self] n in
            let of = (n.object as? AVPlayerItem).map(ObjectIdentifier.init)
            MainActor.assumeIsolated { if let self, of == self.player.currentItem.map(ObjectIdentifier.init) { self.over() } }
        }
        beat = Task { [weak self] in while !Task.isCancelled { self?.tick(); try? await Task.sleep(for: .milliseconds(500)) } }
        begin(item, from: from)
    }
    private func begin(_ i: Item, from: Double?) {
        item = i; step = 0; near = []; parts = []; offer = ""; choice = .init()
        controller.contextualActions = []
        asks?.cancel()
        asks = Task {
            guard let home else { return }
            do {
                let full = try await home.item(i.id)
                item = full
                wish()
                await open(at: from ?? (full.seen ? 0 : full.reached))
                parts = (try? await home.parts(i.id)) ?? []
                if full.isEpisode, let s = full.seriesId { near = (try? await home.list("/Shows/\(s)/Episodes")) ?? []; menus() }
            } catch { fails(error) }
        }
    }
    private func fails(_ e: any Error) {
        guard let t = store.heard(e) else { return }
        trouble = t.code == 415 ? t.why : t.words
        close()
    }
    /// The languages somebody chose last time, when this film has them; else subtitles only for what is spoken in another language.
    private func wish() {
        guard let s = source else { return }
        let sound = store.kept["sound"], words = store.kept["words"], sounds = s.tracks("Audio"), subs = s.tracks("Subtitle")
        if !sound.isEmpty, let now = sounds.first(where: { $0.index == s.defaultAudioStreamIndex }) ?? sounds.first, Words.language(now.language) != sound { choice.sound = sounds.first { Words.language($0.language) == sound }?.index }
        choice.words = (words.isEmpty ? nil : subs.first { Words.language($0.language) == words && $0.isForced != true })?.index ?? subs.first { $0.isForced == true }?.index
    }
    private var source: Source? { item.mediaSources?.first { $0.id == choice.source } ?? item.mediaSources?.first }
    private var now: Double { goTo ?? max(0, player.currentTime().seconds.isFinite ? player.currentTime().seconds : 0) }

    /// Asks Home how to play it, from there.
    private func open(at: Double) async {
        guard let home else { return }
        close()
        do {
            let p = try await home.plays(item.id, choice, from: at, step: step, screen: .here)
            if Task.isCancelled { try? await home.said("/Stopped", item.id, p, at: at, paused: true); return }
            let it = AVPlayerItem(url: p.url)
            it.externalMetadata = labels(item.title, item.isEpisode ? "\(item.number) \(item.name ?? "")" : item.facts, item.overview)
            plays = p; goTo = at
            player.replaceCurrentItem(with: it)
            menus()
            if let u = home.poster(item), let d = await Pictures.load(u)?.pngData() { it.externalMetadata.append(label(.commonIdentifierArtwork, d as NSData)) }
        } catch { fails(error) }
    }
    private func again() { let at = now; asks?.cancel(); asks = Task { await open(at: at) } }

    private func tick() {
        guard let it = player.currentItem, plays != nil else { return }
        if it.status == .failed {
            step += 1
            if step > 2 { trouble = "This Apple TV cannot play this."; close() } else { again() }
            return
        }
        if it.status == .readyToPlay, let at = goTo {
            goTo = nil
            if choice.words != nil, let asset = it.asset as? AVURLAsset { Task { if let g = try? await asset.loadMediaSelectionGroup(for: .legible), let o = g.options.first { it.select(o, in: g) } } }
            if at > 1 { player.seek(to: CMTime(seconds: at, preferredTimescale: 600)) }
            player.play()
            say("")
        }
        let on = player.timeControlStatus == .playing
        if on != was { was = on; store.watches(on); say("/Progress"); if !on { save() } }
        if on { beats += 1; if beats % 20 == 0 { save(); say("/Progress") } }
        propose()
    }
    /// Skipping the intro, and the next episode once the credits begin.
    private func propose() {
        guard goTo == nil else { return }
        let at = now, names = ["Intro": "Skip intro", "Recap": "Skip recap", "Commercial": "Skip ad"]
        let s = parts.first { at >= ($0.startTicks ?? 0) / ticks && at < ($0.endTicks ?? 0) / ticks - 2 && names[$0.type ?? ""] != nil }
        let credits = parts.first { $0.type == "Outro" }.map { ($0.startTicks ?? 0) / ticks } ?? (item.long > 120 ? item.long - 20 : .infinity)
        let key = s.map { "\($0.type ?? "")\($0.startTicks ?? 0)" } ?? (next != nil && at >= credits ? "next" : "")
        guard key != offer else { return }
        offer = key
        if let s, let name = names[s.type ?? ""] { controller.contextualActions = [UIAction(title: name, image: UIImage(systemName: "forward.fill")) { [weak self] _ in self?.player.seek(to: CMTime(seconds: (s.endTicks ?? 0) / ticks, preferredTimescale: 600)) }] }
        else if key == "next" { controller.contextualActions = [UIAction(title: "Next episode", image: UIImage(systemName: "forward.end.fill")) { [weak self] _ in self?.goOn() }] }
        else { controller.contextualActions = [] }
    }
    private var next: Item? { near.firstIndex { $0.id == item.id }.flatMap { $0 + 1 < near.count ? near[$0 + 1] : nil } }
    private func goOn() { if let n = next { save(); begin(n, from: nil) } }
    private func over() { if next != nil { goOn() } else { store.playing = nil } }

    /// Sounds, subtitles, versions and episodes, beside the line of the player.
    private func menus() {
        guard let s = plays?.source else { return }
        func one(_ title: String, _ on: Bool, _ go: @escaping @MainActor () -> Void) -> UIAction { UIAction(title: title, state: on ? .on : .off) { _ in go() } }
        func menu(_ title: String, _ icon: String, _ l: [UIAction]) -> UIMenu { UIMenu(title: title, image: UIImage(systemName: icon), options: .singleSelection, children: l) }
        var l: [UIMenuElement] = []
        let sounds = s.tracks("Audio"), subs = s.tracks("Subtitle"), files = item.mediaSources ?? [], heard = choice.sound ?? s.defaultAudioStreamIndex
        if sounds.count > 1 { l.append(menu("Audio", "waveform", sounds.enumerated().map { n, t in one(Words.track(t, n), t.index == heard) { [weak self] in self?.choose { $0.sound = t.index }; self?.store.kept["sound"] = Words.language(t.language) } })) }
        if !subs.isEmpty {
            let off = one("Off", choice.words == nil) { [weak self] in self?.choose { $0.words = nil }; self?.store.kept["words"] = "" }
            l.append(menu("Subtitles", "captions.bubble", [off] + subs.enumerated().map { n, t in one(Words.track(t, n), t.index == choice.words) { [weak self] in self?.choose { $0.words = t.index }; self?.store.kept["words"] = Words.language(t.language) } }))
        }
        if files.count > 1 { l.append(menu("Versions", "square.stack", files.map { f in one(f.name ?? "", f.id == s.id) { [weak self] in self?.choose { $0 = .init(source: f.id) } } })) }
        if near.count > 1 { l.append(menu("Episodes", "list.bullet", near.map { e in one("\(e.number)  \(e.name ?? "")", e.id == item.id) { [weak self] in guard let self, e.id != item.id else { return }; save(); begin(e, from: nil) } })) }
        controller.transportBarCustomMenuItems = l
    }
    private func choose(_ change: (inout Home.Choice) -> Void) {
        var c = choice
        // Home gives the numbers of another file in another way, so this one is named.
        c.source = c.source ?? plays?.source.id
        change(&c)
        guard c != choice else { return }
        choice = c; step = 0
        again()
    }

    // ---- what Home is told

    private func say(_ what: String) {
        guard let home, let p = plays else { return }
        let id = item.id, at = now, paused = player.timeControlStatus == .paused
        Task { try? await home.said(what, id, p, at: at, paused: paused) }
    }
    @discardableResult private func save() -> Task<Void, Never>? {
        guard let home, plays != nil, goTo == nil, now > 0 else { return nil }
        let id = item.id, at = now
        return Task { try? await home.keep(id, at: at) }
    }
    /// Home may stop changing it.
    private func close() {
        guard plays != nil else { return }
        say("/Stopped")
        plays = nil
        player.replaceCurrentItem(with: nil)
    }
    func end() {
        let kept = save()
        asks?.cancel(); beat?.cancel(); ended.map(NotificationCenter.default.removeObserver)
        close()
        // The lists are read again once Home knows the place.
        Task { [store] in await kept?.value; store.changed() }
    }
}

// ---- channels

/// Home fetches a channel from its service and gives it in pieces, by a ticket (docs/home.md, "Other screens").
@MainActor @Observable final class ChannelPlayer: NSObject, Player, @preconcurrency AVPlayerViewControllerDelegate {
    let controller = AVPlayerViewController()
    private(set) var trouble: String?
    @ObservationIgnored private let store: Store
    @ObservationIgnored private let player = AVPlayer()
    @ObservationIgnored private let group: String
    @ObservationIgnored private var channel: Channel
    @ObservationIgnored private var at: Int
    @ObservationIgnored private var ticket: String?
    @ObservationIgnored private var tries = 0
    @ObservationIgnored private var good = Date.now
    @ObservationIgnored private var beats = 0
    @ObservationIgnored private var was = false
    @ObservationIgnored private var asks: Task<Void, Never>?
    @ObservationIgnored private var beat: Task<Void, Never>?

    init(_ store: Store, _ c: Channel, group: String, at: Int) {
        self.store = store; channel = c; self.group = group; self.at = at
        super.init()
        controller.player = player
        controller.delegate = self
        controller.allowsPictureInPicturePlayback = false
        beat = Task { [weak self] in while !Task.isCancelled { self?.tick(); try? await Task.sleep(for: .seconds(1)) } }
        open()
    }
    private func open(after seconds: Double = 0) {
        asks?.cancel()
        let c = channel, old = ticket
        ticket = nil; beats = 0; good = .now
        player.replaceCurrentItem(with: nil)
        asks = Task {
            guard let home = store.home else { return }
            // A service with one screen gives nothing new before the last one is given back.
            if let old { try? await home.end(ticket: old) }
            if seconds > 0 { try? await Task.sleep(for: .seconds(seconds)) }
            guard !Task.isCancelled else { return }
            do {
                let t = try await home.ticket(c.id, screen: .here)
                guard !Task.isCancelled else { try? await home.end(ticket: t.id); return }
                ticket = t.id; good = .now
                let it = AVPlayerItem(url: t.url)
                it.externalMetadata = labels(c.now?.name ?? c.name, c.name, c.now?.about)
                player.replaceCurrentItem(with: it)
                player.play()
            } catch {
                guard !Task.isCancelled, let t = store.heard(error) else { return }
                switch (t.code, t.why) {
                case (403, "limit"): trouble = "This channel is not for you."
                case (403, _): trouble = "Live TV does not play away from home by this address."
                case (503, "ffmpeg"): trouble = "Home cannot give channels to a TV yet. Its converter is missing."
                default: retry()
                }
            }
        }
    }
    /// Cut off: once more, a little later each time.
    private func retry() {
        tries += 1
        if tries > 4 { trouble = "\(channel.name) does not answer now. Try another channel." } else { open(after: 0.5 * pow(2, Double(tries))) }
    }
    private func tick() {
        guard trouble == nil, ticket != nil, let it = player.currentItem else { return }
        let on = player.timeControlStatus == .playing
        if on != was { was = on; store.watches(on) }
        if on || player.timeControlStatus == .paused { good = .now } else if Date.now.timeIntervalSince(good) > 25 { return retry() }
        if it.status == .failed { return retry() }
        guard on, let home = store.home else { return }
        let c = channel
        beats += 1
        if beats == 8 { tries = 0; Task { try? await home.last(c.id) } }
        if beats >= 8, beats % 30 == 8 { Task { try? await home.playing(c) } }
    }
    /// The channel beside this one.
    private func go(_ by: Int) async -> Bool {
        guard let home = store.home else { return false }
        do {
            var n = at + by
            let all = try await home.channels(group, from: max(0, n)).count
            guard all > 0 else { return false }
            n = (n % all + all) % all
            guard let c = try await home.channels(group, from: n).channels.first else { return false }
            (channel, at, tries) = (c, n, 0)
            open()
            return true
        } catch { store.heard(error); return false }
    }
    func playerViewController(_ c: AVPlayerViewController, skipToNextChannel done: @escaping (Bool) -> Void) { Task { done(await go(1)) } }
    func playerViewController(_ c: AVPlayerViewController, skipToPreviousChannel done: @escaping (Bool) -> Void) { Task { done(await go(-1)) } }

    func end() {
        asks?.cancel(); beat?.cancel()
        player.replaceCurrentItem(with: nil)
        guard let home = store.home else { return }
        Task { [ticket, store] in
            try? await home.playing(nil)
            if let ticket { try? await home.end(ticket: ticket) }
            store.changed()
        }
    }
}
