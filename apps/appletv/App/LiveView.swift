import SwiftUI

/// The groups, their channels with what is on now, and more about the one that is highlighted.
struct LiveView: View {
    @Environment(Store.self) private var store
    @State private var groups: [ChannelGroup] = []
    @State private var group = ""
    @State private var channels: [Channel] = []
    @State private var count = 0
    @State private var trouble: String?
    @State private var lit: Channel?
    @FocusState private var focus: String?

    var body: some View {
        ZStack {
            if let trouble { Notice(words: trouble) { Task { await load() } } }
            else if groups.isEmpty { ProgressView() }
            else {
                HStack(alignment: .top, spacing: 44) {
                    ScrollView { LazyVStack(alignment: .leading, spacing: 14) { ForEach(groups) { g in
                        Button { Task { await choose(g.id) } } label: { HStack { Text(g.name).lineLimit(1).foregroundStyle(picked(g.id == group)); Spacer() } }.accessibilityAddTraits(g.id == group ? .isSelected : [])
                    } }.padding(24) }.frame(width: 400).focusSection()
                    ScrollView {
                        if channels.isEmpty { Text(group == "hearts" ? "No favourites yet. Hold the button on a channel to add it." : "Nothing here").foregroundStyle(Color.soft).padding(.top, 60) }
                        LazyVStack(spacing: 16) { ForEach(Array(channels.enumerated()), id: \.element.id) { n, c in
                            Button { store.playing = .channel(c, group: group, at: n) } label: { ChannelRow(channel: c) }.buttonStyle(.card).focused($focus, equals: c.id)
                                .contextMenu { Button(c.heart == true ? "Take out of favourites" : "Add to favourites", systemImage: c.heart == true ? "heart.slash" : "heart") { Task { await heart(c) } } }
                                .task { if n == channels.count - 1 { await more() } }
                        } }.padding(24)
                    }.focusSection()
                    about.frame(width: 470, alignment: .topLeading)
                }
                .scrollIndicators(.hidden).font(.system(size: 28))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onChange(of: focus) { _, f in if let c = channels.first(where: { $0.id == f }) { lit = c } }
        .task(id: store.news) {
            await load()
            // What was on is over after a while.
            while !Task.isCancelled { try? await Task.sleep(for: .seconds(30)); if !Task.isCancelled, channels.contains(where: { ($0.now?.stop ?? 0) < Date.now.timeIntervalSince1970 * 1000 }) { await choose(group) } }
        }
    }
    @ViewBuilder private var about: some View {
        if let c = lit ?? channels.first {
            VStack(alignment: .leading, spacing: 14) {
                Text(c.name).foregroundStyle(Color.soft)
                Text(c.now?.name ?? c.name).font(.system(size: 42, weight: .bold)).lineLimit(3)
                if let n = c.now {
                    Text(n.times).foregroundStyle(Color.lilac)
                    if let a = n.about, !a.isEmpty { Text(a).font(.system(size: 26)).lineLimit(8).foregroundStyle(.white.opacity(0.85)) }
                }
                if let n = c.next { Text("Next, \(Programme.clock(n.start))").foregroundStyle(Color.soft).padding(.top, 20); Text(n.name).lineLimit(2) }
            }
            .padding(.top, 24)
        }
    }

    private func load() async {
        do {
            guard let g = try await store.home?.live() else { return }
            let own = g.groups.filter { $0.own == true }
            groups = own.prefix(1) + [ChannelGroup(id: "", name: "All channels", count: g.count)] + own.dropFirst() + g.groups.filter { $0.own != true }
            if !groups.contains(where: { $0.id == group }) { group = "" }
            trouble = nil
            await choose(group)
        } catch { if let t = store.heard(error), groups.isEmpty { trouble = t.words } }
    }
    private func choose(_ id: String) async {
        let same = id == group
        group = id
        do {
            guard let r = try await store.home?.channels(id, from: 0), group == id else { return }
            // Those further down stay until somebody comes near them again.
            channels = same && channels.count > r.channels.count ? r.channels + channels.dropFirst(r.channels.count) : r.channels
            count = r.count
            lit = channels.first { $0.id == lit?.id } ?? channels.first
        } catch { if let t = store.heard(error), !same || channels.isEmpty { trouble = t.words } }
    }
    private func more() async {
        let id = group
        guard channels.count < count, let r = try? await store.home?.channels(id, from: channels.count), group == id else { return }
        let had = Set(channels.map(\.id))
        channels += r.channels.filter { !had.contains($0.id) }
    }
    private func heart(_ c: Channel) async {
        do { try await store.home?.heart(c.id, c.heart != true); await choose(group) } catch { store.heard(error) }
    }
}
struct ChannelRow: View {
    @Environment(Store.self) private var store
    let channel: Channel
    var body: some View {
        HStack(spacing: 22) {
            Text(channel.number.flatMap { $0 > 0 ? String($0) : nil } ?? "").font(.system(size: 24).monospacedDigit()).foregroundStyle(Color.soft).frame(width: 60, alignment: .trailing)
            Picture(url: store.home?.picture(channel), fit: .fit) { Text(channel.name.split(separator: " ").prefix(3).compactMap(\.first).map(String.init).joined().uppercased()).font(.system(size: 26, weight: .bold)).foregroundStyle(Color.soft) }
                .frame(width: 116, height: 72).background(Color.white.opacity(0.06), in: .rect(cornerRadius: 10)).clipShape(.rect(cornerRadius: 10))
            VStack(alignment: .leading, spacing: 6) {
                Text(channel.name).font(.system(size: 28, weight: .semibold)).lineLimit(1)
                if let n = channel.now { Text(n.name).font(.system(size: 24)).foregroundStyle(Color.soft).lineLimit(1); Line(part: n.part) }
            }
            Spacer(minLength: 0)
            if channel.heart == true { Image(systemName: "heart.fill").foregroundStyle(Color.lilac) }
        }
        .padding(16).frame(maxWidth: .infinity, minHeight: 116).background(Color.card)
        .accessibilityElement().accessibilityLabel([channel.name, channel.now?.name ?? "", channel.heart == true ? "Favourite" : ""].filter { !$0.isEmpty }.joined(separator: ", "))
    }
}
