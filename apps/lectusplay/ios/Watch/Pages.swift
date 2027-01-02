import SwiftUI

/// Shrinks a little under the finger.
struct Pressed: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View {
    configuration.label.scaleEffect(configuration.isPressed ? 0.94 : 1).opacity(configuration.isPressed ? 0.8 : 1).animation(.easeOut(duration: 0.12), value: configuration.isPressed)
  }
}

/// The wide button at the bottom.
struct Big<Label: View>: View {
  let s: Scale
  var quiet = false
  let act: () -> Void
  @ViewBuilder var label: () -> Label
  var body: some View {
    Button(action: act) {
      HStack(spacing: 9) { label() }.font(schibsted(s.body, 600)).foregroundStyle(.white).lineLimit(1).minimumScaleFactor(0.7)
        .padding(.horizontal, 12).frame(maxWidth: .infinity, minHeight: 50).background(quiet ? Hue.glass : Hue.purple, in: Capsule())
    }.buttonStyle(Pressed())
  }
}

// ---------------------------------------------------------------- the first page

struct RemotePage: View {
  @ObservedObject var m: Model
  @Environment(\.isLuminanceReduced) private var dark
  var body: some View {
    GeometryReader { g in
      let s = Scale(g.size)
      TimelineView(.periodic(from: .now, by: 15)) { t in
        ZStack(alignment: .top) {
          Color.black
          if let d = m.state.chosen, !d.there { away(d, s) } else if m.alone, m.state.now == nil { lost(s) } else if let n = m.state.now { remote(n, s, m.time(t.date)) } else { nothing(s) }
        }
      }
    }.ignoresSafeArea()
  }

  @ViewBuilder private func remote(_ n: WristState.Now, _ s: Scale, _ t: Date) -> some View {
    VStack(spacing: 2) {
      ViewThatFits(in: .horizontal) {
        Text(n.title).font(schibsted(s.title, 700)).tracking(-0.2).lineLimit(1)
        Text(n.title).font(schibsted(s.large ? 18 : 17, 700)).tracking(-0.2).lineLimit(2).minimumScaleFactor(0.8)
      }.foregroundStyle(dark ? Color(hex: 0xD5D0DE) : .white)
      Text(n.under(t)).font(schibsted(s.small)).lineLimit(1).minimumScaleFactor(0.8).foregroundStyle(dark ? Color(hex: 0x8D879B) : Hue.soft)
    }.multilineTextAlignment(.center).frame(width: s.w - s.x(28), height: s.y(70)).padding(.top, s.y(50))
      .accessibilityElement(children: .combine)
    HStack(spacing: s.x(8)) {
      key(n.live ? "previous" : "back10", n.live ? "Previous channel" : "Back 10 seconds", 52, s) { m.press(n.live ? "before" : "back") }
      key(n.paused ? "play" : "pause", n.paused ? "Play" : "Pause", 72, s) { m.press("pause") }.modifier(Pinch())
      key(n.live ? "next" : "forward10", n.live ? "Next channel" : "Forward 10 seconds", 52, s) { m.press(n.live ? "next" : "on") }
    }.frame(width: s.w, height: s.x(72)).padding(.top, s.y(129))
    low(n.part(t), s).frame(width: s.w - s.x(60), height: 18).padding(.top, s.y(210))
  }

  /// The line; while the crown turns, which way it goes: the TV does not say how loud it is.
  @ViewBuilder private func low(_ part: Double?, _ s: Scale) -> some View {
    if !m.said.isEmpty {
      Text(m.said).font(schibsted(s.tiny)).foregroundStyle(Hue.soft).multilineTextAlignment(.center).lineLimit(2).minimumScaleFactor(0.75).fixedSize(horizontal: false, vertical: true).frame(width: s.w - s.x(40))
    } else if m.turning != 0 {
      HStack(spacing: 8) { Ic("sound").frame(width: 18, height: 18); Text(m.turning > 0 ? "Louder" : "Quieter").font(schibsted(s.small, 600)) }
    } else if let part { Bar(part: part) }
  }

  private func key(_ icon: String, _ label: String, _ size: CGFloat, _ s: Scale, _ act: @escaping () -> Void) -> some View {
    let main = size > 60, d = max(s.x(size), 44)
    return Button(action: act) {
      Ic(icon).opacity(dark ? 0.45 : 1).padding(d * (main ? 0.28 : 0.23)).frame(width: d, height: d)
        .background { if dark { Circle().strokeBorder(.white.opacity(0.33), lineWidth: 1.5) } else { Circle().fill(main ? Hue.purple : Hue.glass) } }.contentShape(Circle())
    }.buttonStyle(Pressed()).accessibilityLabel(label)
  }

  @ViewBuilder private func nothing(_ s: Scale) -> some View {
    Words(icon: "tv", title: "Nothing is playing", note: m.said.isEmpty ? m.state.chosen?.name ?? "" : m.said, s: s).padding(.top, s.y(50))
    if let r = m.state.resume, !r.id.isEmpty {
      Big(s: s, act: { m.press("resume", r.id) }) {
        Ic("play").frame(width: 22, height: 22)
        VStack(alignment: .leading, spacing: 0) { Text("Continue"); Text(r.title).font(schibsted(s.tiny)).foregroundStyle(Color(hex: 0xE9DEFF)) }
      }.padding(.horizontal, s.x(8)).padding(.bottom, 10).frame(maxHeight: .infinity, alignment: .bottom)
    }
  }

  @ViewBuilder private func away(_ d: WristState.Device, _ s: Scale) -> some View {
    Words(icon: "unplug", title: "\(d.name) does not answer", note: d.kind == "phone" ? "Open LectusPlay there." : "Open LectusPlay on the TV.", s: s).padding(.top, s.y(s.large ? 50 : 38))
    again(s)
  }

  @ViewBuilder private func lost(_ s: Scale) -> some View {
    Words(icon: "phone", title: "Your iPhone is out of reach", note: "Bring it closer.", s: s).padding(.top, s.y(s.large ? 50 : 38))
    again(s)
  }

  private func again(_ s: Scale) -> some View {
    Big(s: s, quiet: true, act: { m.busy = true; m.press("look") }) { Text(m.busy ? "One moment" : "Try again") }.padding(.horizontal, s.x(8)).padding(.bottom, 10).frame(maxHeight: .infinity, alignment: .bottom)
  }
}

/// Two fingers together press it, on the watches that know that.
private struct Pinch: ViewModifier {
  func body(content: Content) -> some View {
    #if os(watchOS)
      if #available(watchOS 11, *) { content.handGestureShortcut(.primaryAction) } else { content }
    #else
      content
    #endif
  }
}

/// What is missing, and the one thing that helps.
struct Words: View {
  let icon, title, note: String
  let s: Scale
  var large = false
  var body: some View {
    VStack(spacing: 5) {
      Ic(icon, Hue.lilac).frame(width: large ? 54 : 36, height: large ? 54 : 36).padding(.bottom, 1)
      Text(title).font(schibsted(s.large ? 19 : 18, 700)).lineLimit(3).fixedSize(horizontal: false, vertical: true)
      Text(note).font(schibsted(s.small)).foregroundStyle(Hue.soft).fixedSize(horizontal: false, vertical: true)
    }.multilineTextAlignment(.center).frame(width: s.w - s.x(32)).accessibilityElement(children: .combine)
  }
}

struct FirstPage: View {
  var body: some View {
    GeometryReader { g in
      let s = Scale(g.size)
      Words(icon: "phone", title: "Open LectusPlay on your iPhone", note: "Your TV and favourites come over by themselves.", s: s, large: true).padding(.top, s.y(62)).frame(maxWidth: .infinity)
    }.background(.black).ignoresSafeArea()
  }
}

// ---------------------------------------------------------------- lists

struct Row<Lead: View, End: View>: View {
  let title, note: String
  var part: Double?
  var here = false, off = false
  let s: Scale
  let lead: Lead, end: End
  init(_ title: String, _ note: String, part: Double? = nil, here: Bool = false, off: Bool = false, s: Scale, @ViewBuilder lead: () -> Lead, @ViewBuilder end: () -> End) {
    self.title = title; self.note = note; self.part = part; self.here = here; self.off = off; self.s = s; self.lead = lead(); self.end = end()
  }
  var body: some View {
    HStack(spacing: 10) {
      lead
      VStack(alignment: .leading, spacing: 0) {
        Text(title).font(schibsted(s.body, 600)).foregroundStyle(off ? Hue.dim : .white).lineLimit(2)
        if !note.isEmpty { Text(note).font(schibsted(s.tiny)).foregroundStyle(off ? Hue.dim : here ? Color(hex: 0xE3D5FF) : Hue.soft).lineLimit(1) }
        if let part { Bar(part: part, high: 3).padding(.top, 5) }
      }.frame(maxWidth: .infinity, alignment: .leading)
      end
    }.multilineTextAlignment(.leading).padding(.horizontal, 14).padding(.vertical, 9).frame(minHeight: 58).background(here ? Hue.here : Hue.row, in: RoundedRectangle(cornerRadius: 20)).contentShape(RoundedRectangle(cornerRadius: 20))
      .accessibilityElement(children: .combine)
  }
}

struct DeviceRows: View {
  @ObservedObject var m: Model
  let s: Scale
  var done: () -> Void = {}
  var body: some View {
    VStack(spacing: 4) {
      ForEach(m.state.devices) { d in
        let here = d.id == m.state.chosen?.id
        Button { if !here { m.press("device", d.id) }; done() } label: {
          Row(d.name, !d.there ? "Does not answer" : d.sub.isEmpty ? "Nothing playing" : d.sub, here: here, off: !d.there, s: s) { Ic(Ic.of(d.kind)).frame(width: 24, height: 24).opacity(d.there ? 1 : 0.5) } end: { if here { Ic("check").frame(width: 24, height: 24) } }
        }.buttonStyle(Pressed()).disabled(!d.there && !here).accessibilityAddTraits(here ? .isSelected : [])
      }
    }.padding(.horizontal, s.x(8))
  }
}

/// One row for each favourite channel; `Link` is what leads to its page.
struct OnNowRows<Link: View>: View {
  @ObservedObject var m: Model
  let s: Scale, t: Date
  @ViewBuilder var link: (WristState.Channel, AnyView) -> Link
  var body: some View {
    LazyVStack(spacing: 4) {
      ForEach(m.state.on) { c in
        let p = c.show(t), here = m.state.playing?.id == c.id
        link(c, AnyView(Row(p?.name ?? c.name, p == nil ? "" : c.name, part: p?.part(t), here: here, s: s) {} end: { if here { Ic(Ic.of(m.state.chosen?.kind ?? "tv")).frame(width: 24, height: 24) } }))
      }
    }.padding(.horizontal, s.x(8))
  }
}

struct NoFavourites: View {
  let s: Scale
  var body: some View { Words(icon: "heart", title: "No favourites yet", note: "Tap the heart of a channel on your phone.", s: s, large: true).frame(maxWidth: .infinity) }
}

struct ChannelPage: View {
  @ObservedObject var m: Model
  let id: String
  @State private var starting = false
  var body: some View {
    GeometryReader { g in
      let s = Scale(g.size)
      TimelineView(.periodic(from: .now, by: 30)) { time in
        let t = m.time(time.date), c = m.state.channel(id), p = c?.show(t), next = c?.next(t)
        ZStack(alignment: .topLeading) {
          Color.black
          VStack(alignment: .leading, spacing: 3) {
            if p != nil { Text(c?.name ?? "").font(schibsted(s.small)).foregroundStyle(Hue.soft).lineLimit(1) }
            Text(p?.name ?? c?.name ?? "This channel is gone").font(schibsted(s.title, 700)).tracking(-0.2).lineLimit(3).minimumScaleFactor(0.8)
            if let p {
              Bar(part: p.part(t)).padding(.top, 5).padding(.bottom, 4)
              Text(p.hours).font(schibsted(s.small)).foregroundStyle(Hue.soft)
            } else if let next { Text("\(clock(next.from)) \(next.name)").font(schibsted(s.small)).foregroundStyle(Hue.soft).lineLimit(2) }
          }.accessibilityElement(children: .combine).padding(.horizontal, s.x(16)).padding(.top, s.y(56)).padding(.bottom, 64)
          VStack(spacing: 0) {
            Spacer(minLength: 0)
            if !m.said.isEmpty { Text(m.said).font(schibsted(s.tiny)).multilineTextAlignment(.center).frame(maxWidth: .infinity, minHeight: 50).padding(.horizontal, 12).background(Hue.row, in: RoundedRectangle(cornerRadius: 22)) }
            else if let words = m.start {
              Big(s: s, act: { start() }) { if starting { Text("One moment") } else { Ic(Ic.of(m.state.chosen?.kind ?? "tv")).frame(width: 22, height: 22); Text(words) } }.disabled(starting)
            } else { Text("Choose your TV on the first page to start it there.").font(schibsted(s.tiny)).foregroundStyle(Hue.soft).multilineTextAlignment(.center).frame(maxWidth: .infinity) }
          }.padding(.horizontal, s.x(8)).padding(.bottom, 10)
        }
      }
    }.ignoresSafeArea()
  }

  private func start() {
    starting = true
    Task { let ok = await m.watch(id); starting = false; tapped(ok) }
  }
}

/// A tap on the wrist: it has started, or it has not.
func tapped(_ ok: Bool) {
  #if os(watchOS)
    WKInterfaceDevice.current().play(ok ? .success : .failure)
  #endif
}

// ---------------------------------------------------------------- a match is about to begin

/// The colours and letters of two sides. No badges: those belong to the clubs.
struct DuelArt: View {
  let b: WristState.Bell
  var body: some View {
    LinearGradient(stops: [.init(color: Color(b.oneColor, or: 0x2E4A8C), location: 0.18), .init(color: Color(b.twoColor, or: 0xA93B52), location: 0.82)], startPoint: .leading, endPoint: .trailing)
      .overlay { HStack { side(b.one); side(b.two) }.padding(.horizontal, 12) }.frame(height: 54).clipShape(RoundedRectangle(cornerRadius: 18)).accessibilityHidden(true)
  }
  private func side(_ letters: String) -> some View {
    ZStack {
      let p = drawn("M1 4Q19-1 37 4V23C37 34 27 39 19 43 11 39 1 34 1 23Z")
      p.fill(.white.opacity(0.2)); p.stroke(.white, lineWidth: 1.5)
      Text(letters).font(schibsted(15, 700)).offset(y: -2)
    }.frame(width: 38, height: 44).frame(maxWidth: .infinity)
  }
}

struct BellLook: View {
  let b: WristState.Bell
  var s = Scale(CGSize(width: 208, height: 248))
  var button = "Watch on TV"
  var act: () -> Void = {}
  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      if b.duel { DuelArt(b: b).padding(.bottom, 7) }
      VStack(alignment: .leading, spacing: 1) {
        Text(b.title).font(schibsted(18, 700)).lineLimit(3).fixedSize(horizontal: false, vertical: true)
        Text(b.when).font(schibsted(15)).foregroundStyle(Hue.soft).lineLimit(2).fixedSize(horizontal: false, vertical: true)
      }.padding(.horizontal, 10).padding(.bottom, 14).accessibilityElement(children: .combine)
      Big(s: s, act: act) { Ic("tv").frame(width: 22, height: 22); Text(button) }
    }.foregroundStyle(.white)
  }
}
