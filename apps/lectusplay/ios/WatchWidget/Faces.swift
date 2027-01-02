import SwiftUI

/// The next reminder in the wide place of a watch face.
struct WideFace: View {
  let b: WristState.Bell?, t: Date
  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack(spacing: 6) { Ic("bell").frame(width: 17, height: 17); Text(b?.words(t) ?? "LectusPlay").fontWeight(.semibold).foregroundStyle(Hue.lilac) }
      Text(b?.title ?? "No reminders").lineLimit(1)
      if let on = b?.on, !on.isEmpty { Text(on).lineLimit(1).foregroundStyle(Hue.soft) }
    }.font(.system(size: 17, weight: .medium, design: .rounded)).minimumScaleFactor(0.8).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
  }
}

/// The same in a round place.
struct RoundFace: View {
  let b: WristState.Bell?, t: Date
  /// "21:15", "9 min", "Now", and only the day when it is another one
  private var words: String {
    guard let w = b?.words(t) else { return "" }
    return w.hasPrefix("In ") ? String(w.dropFirst(3)) : w.hasPrefix("Tomorrow") ? "Tmrw" : String(w.split(separator: " ").first ?? "")
  }
  var body: some View {
    VStack(spacing: 1) { Ic("bell").frame(width: b == nil ? 22 : 16, height: b == nil ? 22 : 16); if b != nil { Text(words).font(.system(size: 14, weight: .semibold, design: .rounded)).lineLimit(1).minimumScaleFactor(0.7) } }
  }
}

/// In the Smart Stack there is room for a button.
struct StackFace<Start: View>: View {
  let b: WristState.Bell, t: Date
  @ViewBuilder var start: () -> Start
  var body: some View {
    HStack(spacing: 8) {
      VStack(alignment: .leading, spacing: 0) {
        Text(b.words(t)).font(.system(size: 15, weight: .semibold, design: .rounded)).foregroundStyle(Hue.lilac)
        Text(b.title).font(.system(size: 17, weight: .semibold, design: .rounded)).lineLimit(2).minimumScaleFactor(0.8)
      }.frame(maxWidth: .infinity, alignment: .leading)
      start()
    }
  }
}

struct StartSign: View { var body: some View { Ic("play").padding(10).frame(width: 46, height: 46).background(Hue.purple, in: Circle()) } }
