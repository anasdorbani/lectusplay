import SwiftUI

/// The page of a movie, a show or an episode.
struct TitleView: View {
    @Environment(Store.self) private var store
    @State var item: Item
    @State private var next: Item?
    @State private var seasons: [Item] = []
    @State private var season: String?
    @State private var episodes: [Item] = []
    @State private var like: [Item] = []
    @State private var trouble: String?
    @State private var there = false

    var body: some View {
        ZStack {
            if let trouble { Notice(words: trouble) { Task { await load() } } } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 34) {
                        Tell(item: item, lines: 4).frame(minHeight: 430, alignment: .bottomLeading)
                        buttons
                        if !seasons.isEmpty { show }
                        if let c = cast { Text(c).font(.system(size: 26)).foregroundStyle(Color.soft).lineLimit(2).frame(width: 1300, alignment: .leading) }
                        if !like.isEmpty {
                            Text("More like this").font(.system(size: 30, weight: .semibold)).accessibilityAddTraits(.isHeader)
                            ScrollView(.horizontal) { LazyHStack(spacing: 36) { ForEach(like) { i in NavigationLink(value: i) { Poster(item: i) }.buttonStyle(.card) } } }.scrollClipDisabled().scrollIndicators(.hidden)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 60)
                }
                .scrollIndicators(.hidden)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity).background { Backdrop(url: store.home?.backdrop(item)) }
        .toolbar(.hidden, for: .tabBar)
        .task(id: store.news) { await load() }
    }
    private var cast: String? {
        let l = (item.people ?? []).filter { $0.type == "Actor" }.compactMap(\.name).prefix(8)
        return l.isEmpty ? nil : "With " + l.joined(separator: ", ")
    }

    private var buttons: some View {
        HStack(spacing: 26) {
            if item.isShow {
                if let n = next { Button { store.playing = .film(n, from: nil) } label: { Label((n.reached > 0 ? "Continue " : "Play ") + n.number, systemImage: "play.fill") }.buttonStyle(.borderedProminent).tint(.purple7) }
                else if there { Text("No episodes here").foregroundStyle(Color.soft) }
            } else {
                let on = item.reached > 0 && !item.seen
                Button { store.playing = .film(item, from: nil) } label: { Label(on ? "Continue, \(item.left)" : "Play", systemImage: "play.fill") }.buttonStyle(.borderedProminent).tint(.purple7)
                if on { Button { store.playing = .film(item, from: 0) } label: { Image(systemName: "arrow.counterclockwise") }.accessibilityLabel("From the start") }
            }
            Button { change(\.isFavorite) { try await $0.love($1, $2) } } label: { Image(systemName: item.loved ? "heart.fill" : "heart").foregroundStyle(picked(item.loved)) }.accessibilityLabel(item.loved ? "In my list" : "My list")
            Button { change(\.played) { try await $0.seen($1, $2) } } label: { Image(systemName: item.seen ? "checkmark.circle.fill" : "checkmark.circle").foregroundStyle(picked(item.seen)) }.accessibilityLabel(item.seen ? "Seen" : "Not seen")
        }
        .font(.system(size: 30, weight: .semibold)).focusSection()
    }
    private var show: some View {
        VStack(alignment: .leading, spacing: 30) {
            if seasons.count > 1 {
                ScrollView(.horizontal) {
                    HStack(spacing: 20) { ForEach(seasons) { s in
                        Button { Task { await choose(s.id) } } label: { Text(s.name ?? "").foregroundStyle(picked(s.id == season)) }.accessibilityAddTraits(s.id == season ? .isSelected : [])
                    } }
                }
                .scrollClipDisabled().scrollIndicators(.hidden).focusSection()
            } else { Text(seasons[0].name ?? "").font(.system(size: 30, weight: .semibold)) }
            ScrollViewReader { to in
                ScrollView(.horizontal) { LazyHStack(alignment: .top, spacing: 36) { ForEach(episodes) { episode($0) } } }.scrollClipDisabled().scrollIndicators(.hidden).focusSection()
                    .onChange(of: episodes.map(\.id)) { if let n = next, episodes.contains(where: { $0.id == n.id }) { to.scrollTo(n.id, anchor: .leading) } }
            }
        }
    }
    private func episode(_ e: Item) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Button { store.playing = .film(e, from: nil) } label: { Still(item: e) }.buttonStyle(.card)
                .contextMenu {
                    if e.reached > 0, !e.seen { Button("From the start", systemImage: "arrow.counterclockwise") { store.playing = .film(e, from: 0) } }
                    Button(e.seen ? "Not seen" : "Seen", systemImage: "checkmark.circle") { Task { do { try await store.home?.seen(e.id, !e.seen); await load() } catch { store.heard(error) } } }
                }
            VStack(alignment: .leading, spacing: 2) {
                Text((e.indexNumber.map { "\($0). " } ?? "") + (e.name ?? "")).font(.system(size: 26, weight: .semibold)).lineLimit(1)
                Text([Words.day(e.premiereDate), e.long > 0 ? Words.long(e.long) : ""].filter { !$0.isEmpty }.joined(separator: ", ")).font(.system(size: 22)).foregroundStyle(Color.soft)
            }
            .frame(width: 372, alignment: .leading).accessibilityHidden(true)
        }
        .id(e.id)
    }

    private func load() async {
        guard let h = store.home else { return }
        do {
            item = try await h.item(item.id)
            if item.isShow {
                async let s = h.list("/Shows/\(item.id)/Seasons"), n = h.next(of: item.id)
                next = try? await n
                seasons = (try? await s) ?? []
                if let id = season ?? next?.seasonId ?? seasons.first?.id { await choose(id) }
            }
            there = true; trouble = nil
            if like.isEmpty { like = (try? await h.list("/Items/\(item.id)/Similar", ["limit": "16"])) ?? [] }
        } catch { if let t = store.heard(error), !there { trouble = t.words } }
    }
    private func choose(_ id: String) async {
        season = id
        do { let l = try await store.home?.list("/Shows/\(item.id)/Episodes", ["seasonId": id, "fields": "Overview"]) ?? []; if season == id { episodes = l } } catch { store.heard(error) }
    }
    /// At once on the page; taken back when Home says no.
    private func change(_ what: WritableKeyPath<Item.UserData, Bool?>, _ say: @escaping @Sendable (Home, String, Bool) async throws -> Void) {
        guard let h = store.home else { return }
        let was = item.userData, on = was?[keyPath: what] != true
        var u = was ?? .init()
        u[keyPath: what] = on
        item.userData = u
        let id = item.id
        Task { do { try await say(h, id, on); store.changed() } catch { item.userData = was; store.heard(error) } }
    }
}
