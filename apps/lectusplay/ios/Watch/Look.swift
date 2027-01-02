import SwiftUI

/// The colours of lib/look.dart.
enum Hue {
  static let purple = Color(hex: 0x7C3AED), tile = Color(hex: 0x6D28D9), lilac = Color(hex: 0xC4A5FF), here = Color(hex: 0x4A2390), deep = Color(hex: 0x2B1650)
  static let soft = Color(hex: 0xC9C3D6), dim = Color(hex: 0xA39CB3), row = Color(hex: 0x1F1A28), glass = Color.white.opacity(0.14), line = Color.white.opacity(0.22)
}

extension Color {
  init(hex: UInt32) { self.init(.sRGB, red: Double(hex >> 16 & 255) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255) }

  /// "#3f1d72"; the standard for anything else.
  init(_ words: String, or standard: UInt32) { self.init(hex: words.hasPrefix("#") && words.count == 7 ? UInt32(words.dropFirst(), radix: 16) ?? standard : standard) }
}

/// Schibsted Grotesk, as in the other apps.
func schibsted(_ size: CGFloat, _ weight: Int = 500) -> Font { .custom(weight == 700 ? "SchibstedGrotesk-Bold" : weight == 600 ? "SchibstedGrotesk-SemiBold" : "SchibstedGrotesk-Medium", fixedSize: size) }

/// The same pages on every watch: drawn for 208 by 248 points, and smaller on a smaller one. Words are one step smaller there, as Apple does it.
struct Scale {
  let w, h: CGFloat
  init(_ s: CGSize) { w = max(s.width, 1); h = max(s.height, 1) }
  var large: Bool { w >= 198 }
  /// A distance of the drawing.
  func x(_ n: CGFloat) -> CGFloat { n * w / 208 }
  func y(_ n: CGFloat) -> CGFloat { n * h / 248 }
  var body: CGFloat { large ? 17 : 16 }
  var title: CGFloat { large ? 22 : 20 }
  var small: CGFloat { large ? 15 : 14 }
  var tiny: CGFloat { large ? 14 : 13 }
}

/// An icon, drawn from the same lines as in lib/icons.dart. No files, so the watch face and the app share them.
struct Ic: View {
  let name: String
  var color = Color.white
  init(_ name: String, _ color: Color = .white) { self.name = name; self.color = color }
  struct Part { let d: String; var fill = false; var width: CGFloat = 2.5 }
  static let all: [String: (CGFloat, [Part])] = [
    "play": (30, [Part(d: "M9,6 L24,15 L9,24 Z", fill: true)]),
    "pause": (30, [Part(d: "M10.5,7 V23 M19.5,7 V23", width: 4)]),
    "back10": (24, [Part(d: "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5", width: 2)] + ten),
    "forward10": (24, [Part(d: "M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8 M21 3v5h-5", width: 2)] + ten),
    "next": (30, [Part(d: "M8,7 L19,15 L8,23 Z", fill: true), Part(d: "M23,7 V23")]),
    "previous": (30, [Part(d: "M22,7 L11,15 L22,23 Z", fill: true), Part(d: "M7,7 V23")]),
    "sound": (30, [Part(d: "M5,12 H9 L15,7 V23 L9,18 H5 Z M19,11 A6,6 0 0,1 19,19 M22,8 A10,10 0 0,1 22,22")]),
    "tv": (24, [Part(d: "M4,7h16a2,2 0 0,1 2,2v11a2,2 0 0,1 -2,2h-16a2,2 0 0,1 -2,-2v-11a2,2 0 0,1 2,-2z M17,2L12,7L7,2", width: 2)]),
    "phone": (30, [Part(d: "M10,4 H20 A2,2 0 0,1 22,6 V24 A2,2 0 0,1 20,26 H10 A2,2 0 0,1 8,24 V6 A2,2 0 0,1 10,4 Z M13.5,22 H16.5")]),
    "cast": (24, [Part(d: "M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6M2 12a9 9 0 0 1 8 8M2 16a5 5 0 0 1 4 4M2 20h.01", width: 2)]),
    "check": (30, [Part(d: "M6,16 L12,22 L24,8")]),
    "bell": (30, [Part(d: "M7,21 H23 L21,18 V13 A6,6 0 0,0 9,13 V18 Z M13,25 H17")]),
    "heart": (30, [Part(d: "M15,24 C4,17 5,8 10.5,8 C13,8 15,10.5 15,11.5 C15,10.5 17,8 19.5,8 C25,8 26,17 15,24 Z")]),
    "unplug": (24, [Part(d: "m19 5 3-3 M2 22l3-3 M6.3 20.3a2.4 2.4 0 0 0 3.4 0L12 18l-6-6-2.3 2.3a2.4 2.4 0 0 0 0 3.4Z M7.5 13.5 10 11 M10.5 16.5 13 14 M12 6l6 6 2.3-2.3a2.4 2.4 0 0 0 0-3.4l-2.6-2.6a2.4 2.4 0 0 0-3.4 0Z", width: 2)]),
  ]
  private static let ten = [Part(d: "M9.4 10.4 10.8 9.6V15 M14.6 9.6a1.5 1.5 0 0 1 1.5 1.5v2.4a1.5 1.5 0 0 1-3 0v-2.4a1.5 1.5 0 0 1 1.5-1.5z", width: 1.7)]
  static func of(_ kind: String) -> String { kind == "phone" || kind == "cast" ? kind : "tv" }

  var body: some View {
    GeometryReader { g in
      if let (box, parts) = Self.all[name] {
        let k = min(g.size.width, g.size.height) / box
        ForEach(parts.indices, id: \.self) { i in
          let p = drawn(parts[i].d).applying(.init(scaleX: k, y: k)), s = StrokeStyle(lineWidth: parts[i].width * k, lineCap: .round, lineJoin: .round)
          if parts[i].fill { p.fill(color) }
          p.stroke(color, style: s)
        }
      }
    }.aspectRatio(1, contentMode: .fit).accessibilityHidden(true)
  }
}

/// The sofa of LectusPlay.
struct Mark: View {
  var body: some View {
    GeometryReader { g in
      let k = g.size.width / 192, t = CGAffineTransform(a: 1.05 * k, b: 0, c: 0, d: 1.05 * k, tx: 33 * k, ty: 41 * k)
      Circle().fill(Hue.tile)
      drawn("M34 14H86A14 14 0 0 1 100 28V38.69A12 12 0 0 0 92 50V56A4 4 0 0 1 88 60H32A4 4 0 0 1 28 56V50A12 12 0 0 0 20 38.69V28A14 14 0 0 1 34 14ZM52.5 28.4V45.6Q52.5 49.4 55.8 47.4L69.6 39Q72.8 37 69.6 35L55.8 26.6Q52.5 24.6 52.5 28.4Z").applying(t).fill(.white, style: FillStyle(eoFill: true))
      drawn("M16 42A8 8 0 0 1 24 50V56A8 8 0 0 0 32 64H88A8 8 0 0 0 96 56V50A8 8 0 0 1 112 50V68A12 12 0 0 1 100 80H99V83A3 3 0 0 1 96 86H94A3 3 0 0 1 91 83V80H29V83A3 3 0 0 1 26 86H24A3 3 0 0 1 21 83V80H20A12 12 0 0 1 8 68V50A8 8 0 0 1 16 42Z").applying(t).fill(.white)
    }.aspectRatio(1, contentMode: .fit).accessibilityHidden(true)
  }
}

/// A line that fills up.
struct Bar: View {
  let part: Double
  var high: CGFloat = 5
  @Environment(\.isLuminanceReduced) private var dark
  var body: some View {
    GeometryReader { g in
      Capsule().fill(dark ? Color.white.opacity(0.13) : Hue.line)
      Capsule().fill(dark ? Color(hex: 0x9A94A8) : .white).frame(width: max(high, g.size.width * part))
    }.frame(height: high).accessibilityHidden(true)
  }
}

/// Lines written as in an SVG.
func drawn(_ d: String) -> Path {
  var p = Path(), at = CGPoint.zero, begin = CGPoint.zero, letter: Character = "M"
  let words = d.matches(of: #/[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)/#).map { String($0.output) }
  var i = 0
  func n() -> CGFloat { defer { i += 1 }; return i < words.count ? CGFloat(Double(words[i]) ?? 0) : 0 }
  while i < words.count {
    if let c = words[i].first, c.isLetter { letter = c; i += 1 }
    let rel = letter.isLowercase, o = rel ? at : .zero
    func point() -> CGPoint { let x = n(), y = n(); return CGPoint(x: o.x + x, y: o.y + y) }
    switch letter.uppercased() {
    case "M": at = point(); begin = at; p.move(to: at); letter = rel ? "l" : "L"
    case "L": at = point(); p.addLine(to: at)
    case "H": at.x = o.x + n(); p.addLine(to: at)
    case "V": at.y = o.y + n(); p.addLine(to: at)
    case "C": let a = point(), b = point(); at = point(); p.addCurve(to: at, control1: a, control2: b)
    case "Q": let a = point(); at = point(); p.addQuadCurve(to: at, control: a)
    case "A":
      let r = n(); _ = n(); _ = n(); let big = n() != 0, right = n() != 0, to = point()
      arc(&p, at, to, r, big, right); at = to
    case "Z": p.closeSubpath(); at = begin
    default: i += 1
    }
  }
  return p
}

/// A piece of a circle from one point to another, as SVG means it.
private func arc(_ p: inout Path, _ a: CGPoint, _ b: CGPoint, _ radius: CGFloat, _ big: Bool, _ right: Bool) {
  let dx = b.x - a.x, dy = b.y - a.y, d = (dx * dx + dy * dy).squareRoot()
  guard d > 0 else { return }
  let r = max(radius, d / 2), h = (max(0, r * r - d * d / 4)).squareRoot() * (big == right ? -1 : 1)
  let c = CGPoint(x: (a.x + b.x) / 2 - dy / d * h, y: (a.y + b.y) / 2 + dx / d * h)
  p.addArc(center: c, radius: r, startAngle: .radians(atan2(a.y - c.y, a.x - c.x)), endAngle: .radians(atan2(b.y - c.y, b.x - c.x)), clockwise: !right)
}
