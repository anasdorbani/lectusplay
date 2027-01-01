import SwiftUI

extension Color {
    init(hex: String) {
        let n = UInt32(hex.dropFirst(), radix: 16) ?? 0
        self.init(red: Double(n >> 16 & 255) / 255, green: Double(n >> 8 & 255) / 255, blue: Double(n & 255) / 255)
    }
    static let purple7 = Color(hex: "#7C3AED"), lilac = Color(hex: "#A37BF5")
    static let soft = Color.white.opacity(0.66), card = Color(hex: "#17131F")
}

/// For what is chosen. All else keeps the colour of its button, which changes when the button is highlighted.
func picked(_ on: Bool) -> AnyShapeStyle { on ? AnyShapeStyle(Color.lilac) : AnyShapeStyle(.primary) }

// ---- pictures

#if canImport(UIKit)
typealias Bitmap = UIImage
extension Image { init(bitmap: Bitmap) { self.init(uiImage: bitmap) } }
#else
typealias Bitmap = NSImage
extension Image { init(bitmap: Bitmap) { self.init(nsImage: bitmap) } }
#endif

/// Pictures that were shown before are there at once, also while somebody rolls through a long list.
@MainActor enum Pictures {
    static let all: NSCache<NSURL, Bitmap> = { let c = NSCache<NSURL, Bitmap>(); c.countLimit = 300; return c }()
    static func load(_ u: URL) async -> Bitmap? {
        if let p = all.object(forKey: u as NSURL) { return p }
        guard let (d, r) = try? await URLSession.shared.data(from: u), (r as? HTTPURLResponse)?.statusCode == 200, let p = Bitmap(data: d) else { return nil }
        #if canImport(UIKit)
        let ready = await p.byPreparingForDisplay() ?? p
        #else
        let ready = p
        #endif
        all.setObject(ready, forKey: u as NSURL)
        return ready
    }
}
/// A picture that fades in once it is there; `none` is what stands there until then, and when there is none.
struct Picture<None: View>: View {
    let url: URL?
    var fit = ContentMode.fill
    @ViewBuilder var none: () -> None
    @State private var got: (url: URL, picture: Bitmap)?

    var body: some View {
        let now = url.flatMap { u in Pictures.all.object(forKey: u as NSURL) ?? (got?.url == u ? got?.picture : nil) }
        ZStack {
            if let now { Image(bitmap: now).resizable().aspectRatio(contentMode: fit).transition(.opacity) } else { none() }
        }
        .task(id: url) {
            guard let url, now == nil, let p = await Pictures.load(url) else { return }
            withAnimation(.easeOut(duration: 0.25)) { got = (url, p) }
        }
    }
}
/// What is behind a page: the picture of a title, which goes over into black.
struct Backdrop: View {
    let url: URL?
    var body: some View {
        // Takes the place there is and asks for none, so the words beside it stay where they belong.
        Color.black.overlay { Picture(url: url) { Color.clear } }.clipped()
            .overlay { LinearGradient(stops: [.init(color: .black.opacity(0.9), location: 0), .init(color: .black.opacity(0.35), location: 0.6), .init(color: .black.opacity(0.2), location: 1)], startPoint: .leading, endPoint: .trailing) }
            .overlay { LinearGradient(stops: [.init(color: .black.opacity(0.35), location: 0), .init(color: .black.opacity(0.3), location: 0.3), .init(color: .black, location: 0.72)], startPoint: .top, endPoint: .bottom) }
            .ignoresSafeArea().accessibilityHidden(true)
    }
}

// ---- cards

struct Poster: View {
    @Environment(Store.self) private var store
    let item: Item
    var wide: CGFloat = 220
    var body: some View {
        Picture(url: store.home?.poster(item)) { Text(item.title).font(.caption).multilineTextAlignment(.center).padding(14).foregroundStyle(Color.soft) }
            .frame(width: wide, height: wide * 1.5).background(Color.card)
            .overlay(alignment: .bottom) { Reached(item: item) }
            .overlay(alignment: .topTrailing) { if item.seen { Seen() } }
            .clipShape(.rect(cornerRadius: 12))
            .accessibilityElement().accessibilityLabel([item.title, item.isEpisode ? item.number : "", item.seen ? "Seen" : ""].filter { !$0.isEmpty }.joined(separator: ", "))
    }
}
struct Still: View {
    @Environment(Store.self) private var store
    let item: Item
    var body: some View {
        Picture(url: store.home?.still(item)) { Image(systemName: "play.rectangle").font(.title2).foregroundStyle(Color.soft) }
            .frame(width: 372, height: 209).background(Color.card)
            .overlay(alignment: .bottom) { Reached(item: item) }
            .overlay(alignment: .topTrailing) { if item.seen { Seen() } }
            .clipShape(.rect(cornerRadius: 12))
            .accessibilityElement().accessibilityLabel("\(item.number), \(item.name ?? "")\(item.seen ? ", Seen" : "")")
    }
}
private struct Seen: View {
    var body: some View { Image(systemName: "checkmark").font(.system(size: 18, weight: .bold)).frame(width: 36, height: 36).background(.black.opacity(0.7), in: .circle).padding(10) }
}
/// How far somebody is in it.
private struct Reached: View {
    let item: Item
    var body: some View { if item.reached > 0, !item.seen { Line(part: item.part).padding(12) } }
}
struct Line: View {
    let part: Double
    var body: some View {
        GeometryReader { g in Capsule().fill(.white.opacity(0.3)).overlay(alignment: .leading) { Capsule().fill(Color.lilac).frame(width: max(6, g.size.width * part)) } }.frame(height: 6)
    }
}

/// The words of a title: its name or its own lettering, what it is, and the story.
struct Tell: View {
    @Environment(Store.self) private var store
    let item: Item
    var lines = 2
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Picture(url: store.home?.logo(item), fit: .fit) { Text(item.title).font(.system(size: 64, weight: .bold)).lineLimit(lines > 2 ? 2 : 1).minimumScaleFactor(0.7) }
                .frame(maxWidth: 800, maxHeight: lines > 2 ? 160 : 110, alignment: .leading).fixedSize(horizontal: false, vertical: true)
                .accessibilityLabel(item.title)
            if item.isEpisode, let n = item.name { Text(n).font(.system(size: 34, weight: .semibold)) }
            HStack(spacing: 22) {
                Text(item.facts)
                if let r = item.communityRating { Label(r.formatted(.number.precision(.fractionLength(1))), systemImage: "star.fill").labelStyle(Star()) }
                if let a = item.officialRating { Text(a).font(.system(size: 22, weight: .semibold)).padding(.horizontal, 10).padding(.vertical, 3).overlay { RoundedRectangle(cornerRadius: 6).stroke(Color.soft, lineWidth: 2) } }
            }
            .font(.system(size: 28)).foregroundStyle(Color.soft)
            if let o = item.overview, !o.isEmpty { Text(o).font(.system(size: 28)).lineLimit(lines).foregroundStyle(.white.opacity(0.85)) }
        }
        .frame(width: 1100, alignment: .leading)
    }
    private struct Star: LabelStyle {
        func makeBody(configuration c: Configuration) -> some View { HStack(spacing: 8) { c.icon.font(.system(size: 22)).foregroundStyle(Color(hex: "#FFC43D")); c.title } }
    }
}

// ---- when something is not as it should be

/// A plain sentence and a way on.
struct Notice: View {
    var icon = "exclamationmark.circle"
    let words: String
    var button = "Try again"
    var go: (() -> Void)?
    var body: some View {
        VStack(spacing: 34) {
            Image(systemName: icon).font(.system(size: 76, weight: .light)).foregroundStyle(Color.lilac).accessibilityHidden(true)
            Text(words).font(.system(size: 36, weight: .semibold)).multilineTextAlignment(.center).frame(maxWidth: 1000)
            if let go { Button(button, action: go) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// ---- faces

/// The face somebody chose, on their colour (design/brand/faces.json).
struct Face: View {
    let person: Person
    var wide: CGFloat = 200
    private struct Book: Decodable {
        struct Tone: Decodable { let name: String; let tones: [String] }
        struct Shape: Decodable { let name: String; let layers: [Layer] }
        struct Layer: Decodable {
            let tone: Int?, color: String, way: String
            init(from d: any Decoder) throws {
                var l = try d.unkeyedContainer()
                tone = try? l.decode(Int.self)
                color = tone == nil ? try l.decode(String.self) : ""
                way = try l.decode(String.self)
            }
        }
        let colors: [Tone], faces: [Shape]
    }
    private static let book: Book? = Bundle.main.url(forResource: "faces", withExtension: "json").flatMap { try? JSONDecoder().decode(Book.self, from: Data(contentsOf: $0)) }

    var body: some View {
        Canvas { c, size in
            guard let b = Self.book, !b.colors.isEmpty, !b.faces.isEmpty else { return }
            let n = Int(person.id) ?? 0, tones = (b.colors.first { $0.name == person.color } ?? b.colors[n % b.colors.count]).tones, face = b.faces.first { $0.name == person.face } ?? b.faces[n % b.faces.count]
            c.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(hex: tones[0])))
            c.scaleBy(x: size.width / 100, y: size.height / 100)
            for l in face.layers { c.fill(Self.path(l.way), with: .color(Color(hex: l.tone.map { tones[min($0, tones.count - 1)] } ?? l.color)), style: FillStyle(eoFill: true)) }
        }
        .frame(width: wide, height: wide).clipShape(.circle).accessibilityHidden(true)
    }
    /// The faces are drawn with M, L, C and Z only.
    private static func path(_ way: String) -> Path {
        var p = Path(), n: [Double] = [], does: Character = "M"
        func draw() {
            let at = stride(from: 0, to: n.count - 1, by: 2).map { CGPoint(x: n[$0], y: n[$0 + 1]) }
            switch does {
            case "M": if let a = at.first { p.move(to: a); at.dropFirst().forEach { p.addLine(to: $0) } }
            case "L": at.forEach { p.addLine(to: $0) }
            case "C": for k in stride(from: 0, to: at.count - 2, by: 3) { p.addCurve(to: at[k + 2], control1: at[k], control2: at[k + 1]) }
            default: p.closeSubpath()
            }
            n = []
        }
        var word = "", begun = false
        func end() { if let x = Double(word) { n.append(x) }; word = "" }
        for c in way {
            if c.isLetter { end(); if begun { draw() }; does = c; begun = true }
            else if c == " " || c == "," { end() }
            else { if c == "-", !word.isEmpty { end() }; word.append(c) }
        }
        end()
        if begun { draw() }
        return p
    }
}
