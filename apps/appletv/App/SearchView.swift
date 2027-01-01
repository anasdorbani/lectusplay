import SwiftUI

struct SearchView: View {
    @Environment(Store.self) private var store
    @State private var typed = ""
    @State private var found: [Item] = []
    @State private var words = ""

    var body: some View {
        NavigationStack {
            ScrollView {
                if !words.isEmpty { Text(words).foregroundStyle(Color.soft).padding(.top, 120) }
                LazyVGrid(columns: Array(repeating: GridItem(.fixed(250), spacing: 46), count: 6), spacing: 50) {
                    ForEach(found) { i in
                        VStack(spacing: 18) {
                            NavigationLink(value: i) { Poster(item: i, wide: 250) }.buttonStyle(.card)
                            Text(i.isEpisode ? "\(i.number) \(i.name ?? "")" : i.title).font(.system(size: 24)).lineLimit(1).foregroundStyle(Color.soft).frame(width: 250).accessibilityHidden(true)
                        }
                    }
                }
                .padding(.vertical, 40)
            }
            .searchable(text: $typed, prompt: "Movies, shows, episodes")
            .navigationDestination(for: Item.self) { TitleView(item: $0) }
        }
        .task(id: typed) {
            // Only what was typed last counts.
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled, let h = store.home else { return }
            let t = typed.trimmingCharacters(in: .whitespaces)
            do {
                // Until somebody types: what came last.
                let l = t.isEmpty ? try await h.list("/Items/Latest", ["includeItemTypes": "Movie,Series", "limit": "30", "groupItems": "true", "fields": Home.fields])
                    : try await h.page(["searchTerm": t, "includeItemTypes": "Movie,Video,Series,Episode"], from: 0).items
                guard !Task.isCancelled else { return }
                found = l; words = l.isEmpty && !t.isEmpty ? "Nothing found" : ""
            } catch { if let w = store.heard(error) { found = []; words = w.words } }
        }
    }
}
