import SwiftUI

/// Home, Movies and Shows: the highlighted title large, its picture behind, rows below.
struct ShelfView: View {
    enum Place { case home, films, shows }
    struct Row: Identifiable, Equatable { var id: String; var items: [Item] }
    @Environment(Store.self) private var store
    let place: Place
    @State private var rows: [Row]?
    @State private var all: [Item] = []
    @State private var count = 0
    @State private var trouble: String?
    @State private var lit: Item?
    @FocusState private var focus: String?

    var body: some View {
        NavigationStack {
            ZStack(alignment: .topLeading) {
                if let trouble { Notice(words: trouble) { Task { await load() } } }
                else if let rows, rows.isEmpty, all.isEmpty { Notice(icon: "film.stack", words: nothing) { Task { await load() } } }
                else if let rows { shelf(rows) }
                else { ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity).background { Backdrop(url: lit.flatMap { store.home?.backdrop($0) }) }
            .navigationDestination(for: Item.self) { TitleView(item: $0) }
        }
        .task(id: store.news) { await load() }
    }
    private func shelf(_ rows: [Row]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Group { if let i = lit ?? rows.first?.items.first ?? all.first { Tell(item: i).id(i.id).transition(.opacity) } }
                .frame(maxWidth: .infinity, minHeight: 330, maxHeight: 330, alignment: .bottomLeading).animation(.easeOut(duration: 0.2), value: lit?.id)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 22) {
                    ForEach(rows) { r in
                        Text(r.id).font(.system(size: 30, weight: .semibold)).accessibilityAddTraits(.isHeader)
                        ScrollView(.horizontal) { LazyHStack(alignment: .top, spacing: 36) { ForEach(r.items) { card($0, in: r.id) } } }.scrollClipDisabled().scrollIndicators(.hidden)
                    }
                    if !all.isEmpty {
                        Text(place == .films ? "All movies" : "All shows").font(.system(size: 30, weight: .semibold)).accessibilityAddTraits(.isHeader)
                        LazyVGrid(columns: Array(repeating: GridItem(.fixed(250), spacing: 46), count: 6), alignment: .leading, spacing: 50) {
                            ForEach(all) { i in card(i, in: "all", wide: 250).task { if i.id == all.last?.id { await more() } } }
                        }
                    }
                }
                .padding(.top, 34).padding(.bottom, 60)
            }
            .scrollIndicators(.hidden)
        }
        .onChange(of: focus) { _, f in if let f, let i = find(f) { lit = i } }
    }
    private func card(_ i: Item, in row: String, wide: CGFloat = 220) -> some View {
        VStack(spacing: 18) {
            NavigationLink(value: i) { Poster(item: i, wide: wide) }.buttonStyle(.card).focused($focus, equals: row + "|" + i.id)
                // The remote has a key for playing: it goes on where it was.
                .onPlayPauseCommand { Task { await play(i) } }
            Text(row == "all" ? i.title : i.isEpisode ? i.number : i.reached > 0 && !i.seen ? i.left : " ").font(.system(size: 24)).lineLimit(1).foregroundStyle(Color.soft).frame(width: wide)
        }
    }
    private func find(_ f: String) -> Item? {
        let p = f.split(separator: "|", maxSplits: 1).map(String.init)
        return p.count < 2 ? nil : (p[0] == "all" ? all : rows?.first { $0.id == p[0] }?.items ?? []).first { $0.id == p[1] }
    }
    private func play(_ i: Item) async {
        guard i.isShow else { store.playing = .film(i, from: nil); return }
        do { if let e = try await store.home?.next(of: i.id) { store.playing = .film(e, from: nil) } } catch { store.heard(error) }
    }
    private var nothing: String { switch place {
    case .home: "Your movies and shows appear here. Add a folder in Home, on a phone or a computer."
    case .films: "No movies yet. Add a folder in Home, on a phone or a computer."
    case .shows: "No shows yet. Add a folder in Home, on a phone or a computer."
    } }

    private func load() async {
        guard let h = store.home else { return }
        typealias Ask = (String, String, [String: String])
        func on(_ type: String) -> Ask { ("Continue", "/UserItems/Resume", ["includeItemTypes": type, "limit": "20"]) }
        func new(_ title: String, _ type: String) -> Ask { (title, "/Items/Latest", ["includeItemTypes": type, "limit": "30", "groupItems": "true"]) }
        let next: Ask = ("Next episodes", "/Shows/NextUp", ["limit": "20", "enableResumable": "false"])
        let asks: [Ask] = switch place {
        case .home: [on("Movie,Video,Episode"), next, new("New movies", "Movie"), new("New shows", "Series"), ("My list", "/Items", ["isFavorite": "true", "includeItemTypes": "Movie,Video,Series", "recursive": "true", "limit": "30"])]
        case .films: [on("Movie,Video"), new("New", "Movie")]
        case .shows: [on("Episode"), next, new("New", "Series")]
        }
        do {
            let got = try await withThrowingTaskGroup(of: (Int, [Item]).self) { g in
                for (n, a) in asks.enumerated() { g.addTask { (n, try await h.list(a.1, a.2.merging(["fields": Home.fields]) { $1 })) } }
                var l: [Int: [Item]] = [:]
                while let (n, items) = try await g.next() { l[n] = items }
                return l
            }
            if place != .home {
                // As many as were there, so that nobody loses the place.
                let m = try await h.page(grid, from: 0, most: max(60, all.count))
                (all, count) = (m.items, m.totalRecordCount ?? m.items.count)
            }
            rows = asks.indices.compactMap { n in got[n].flatMap { $0.isEmpty ? nil : Row(id: asks[n].0, items: $0) } }
            trouble = nil
            if let l = lit { lit = rows?.lazy.flatMap(\.items).first { $0.id == l.id } ?? all.first { $0.id == l.id } ?? rows?.first?.items.first } else { lit = rows?.first?.items.first ?? all.first }
        } catch { if let t = store.heard(error), rows == nil { trouble = t.words } }
    }
    private var grid: [String: String] { ["includeItemTypes": place == .films ? "Movie,Video" : "Series", "sortBy": "SortName"] }
    private func more() async {
        guard all.count < count, let m = try? await store.home?.page(grid, from: all.count) else { return }
        let had = Set(all.map(\.id))
        all += m.items.filter { !had.contains($0.id) }
    }
}
