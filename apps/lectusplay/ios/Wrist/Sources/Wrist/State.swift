import Foundation

/// What the phone tells the watch (docs/watch.md). A key that is missing means nothing.
struct WristState: Equatable {
  struct Device: Equatable, Identifiable {
    var id, name, kind, sub: String
    var there, chosen: Bool
  }

  /// Places are in seconds; `told` is when `at` was right.
  struct Now: Equatable {
    var title, sub: String
    var live, paused: Bool
    var at, length: Double
    var told: Date
  }

  struct Resume: Equatable { var id, title, sub: String }

  struct Show: Equatable {
    var name: String
    var from, to: Date
    func part(_ t: Date) -> Double { to > from ? min(1, max(0, t.timeIntervalSince(from) / to.timeIntervalSince(from))) : 0 }
    var hours: String { "\(clock(from)) to \(clock(to))" }
  }

  struct Channel: Equatable, Identifiable {
    var id, name: String
    var shows: [Show]
    func show(_ t: Date) -> Show? { shows.first { $0.from <= t && t < $0.to } }
    func next(_ t: Date) -> Show? { shows.filter { $0.from > t }.min { $0.from < $1.from } }
  }

  /// A reminder. `one` and `two` are the letters of the sides, empty when it is no match.
  struct Bell: Equatable, Identifiable {
    var id, title, one, two, oneColor, twoColor, channel, on: String
    var from: Date
  }

  var ready = false
  var devices: [Device] = []
  var now: Now?
  var resume: Resume?
  var on: [Channel] = []
  var bells: [Bell] = []

  var chosen: Device? { devices.first { $0.chosen } ?? devices.first }

  /// The channel that plays on the chosen device.
  var playing: Channel? {
    guard let n = now, n.live else { return nil }
    return on.first { $0.name == n.sub } ?? on.first { $0.name == n.title }
  }

  func channel(_ id: String) -> Channel? {
    on.first { $0.id == id } ?? bells.first { $0.channel == id }.map { Channel(id: id, name: $0.on, shows: []) }
  }
}

// ---- reading

private func text(_ v: Any?) -> String { v as? String ?? "" }
private func number(_ v: Any?) -> Double { (v as? NSNumber)?.doubleValue ?? 0 }
private func yes(_ v: Any?) -> Bool { (v as? NSNumber)?.boolValue ?? false }
private func time(_ v: Any?) -> Date { Date(timeIntervalSince1970: number(v) / 1000) }
private func all(_ v: Any?) -> [[String: Any]] { (v as? [Any] ?? []).compactMap { $0 as? [String: Any] } }

func parsed(_ json: String) -> [String: Any]? { (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] }
func written(_ o: [String: Any]) -> String { (try? JSONSerialization.data(withJSONObject: o, options: [.sortedKeys, .withoutEscapingSlashes])).flatMap { String(data: $0, encoding: .utf8) } ?? "{}" }

extension WristState {
  init?(json: String) { guard let o = parsed(json) else { return nil }; self.init(o) }

  init(_ o: [String: Any]) {
    ready = yes(o["ready"])
    devices = all(o["devices"]).map { Device(id: text($0["id"]), name: text($0["name"]), kind: text($0["kind"]), sub: text($0["sub"]), there: yes($0["there"]), chosen: yes($0["chosen"])) }
    if let n = o["now"] as? [String: Any] { now = Now(title: text(n["title"]), sub: text(n["sub"]), live: yes(n["live"]), paused: yes(n["paused"]), at: number(n["at"]), length: number(n["length"]), told: time(n["told"])) }
    if let r = o["resume"] as? [String: Any] { resume = Resume(id: text(r["id"]), title: text(r["title"]), sub: text(r["sub"])) }
    on = all(o["on"]).map { c in Channel(id: text(c["id"]), name: text(c["name"]), shows: all(c["shows"]).map { Show(name: text($0["name"]), from: time($0["from"]), to: time($0["to"])) }) }
    bells = all(o["bells"]).map(Bell.init).sorted { $0.from < $1.from }
  }
}

extension WristState.Bell {
  init(_ o: [String: Any]) {
    self.init(id: text(o["id"]), title: text(o["title"]), one: text(o["one"]), two: text(o["two"]), oneColor: text(o["oneColor"]), twoColor: text(o["twoColor"]), channel: text(o["channel"]), on: text(o["on"]), from: time(o["from"]))
  }

  /// What a notification of the phone carries (lib/notices_system.dart): "bell " and the reminder as in the state.
  init?(payload: String) {
    guard payload.hasPrefix("bell "), let o = parsed(String(payload.dropFirst(5))) else { return nil }
    self.init(o)
  }
}

// ---- times

/// "21:05", as everywhere in LectusPlay.
func clock(_ t: Date, _ zone: Calendar = .current) -> String {
  let c = zone.dateComponents([.hour, .minute], from: t)
  return String(format: "%02d:%02d", c.hour ?? 0, c.minute ?? 0)
}

func minutes(_ n: Int) -> String { n < 60 ? "\(n) min" : n % 60 == 0 ? "\(n / 60) h" : "\(n / 60) h \(n % 60) min" }

extension WristState.Now {
  /// Where it is now, without asking again.
  func place(_ t: Date) -> Double {
    let p = at + (paused ? 0 : max(0, t.timeIntervalSince(told)))
    return length > 0 ? min(length, p) : p
  }

  /// Nil without a length: then there is no line.
  func part(_ t: Date) -> Double? { length > 0 ? min(1, max(0, place(t) / length)) : nil }

  /// The small line under the title.
  func under(_ t: Date) -> String {
    if live {
      guard length > 0 else { return sub }
      let end = clock(told.addingTimeInterval(length - at))
      return sub.isEmpty ? "Until \(end)" : "\(sub), until \(end)"
    }
    guard length > 0 else { return sub }
    let left = Int(((length - place(t)) / 60).rounded(.up)), words = left <= 0 ? "At the end" : "\(minutes(left)) left"
    // "S1 E2, The name": the number is enough here
    guard let first = sub.split(separator: ",").first, first.range(of: #"^S\d+ E\d+$"#, options: .regularExpression) != nil else { return words }
    return "\(first), \(words)"
  }
}

extension WristState.Bell {
  static let ahead: TimeInterval = 600, after: TimeInterval = 900

  var duel: Bool { !one.isEmpty && !two.isEmpty }
  var when: String { on.isEmpty ? "At \(clock(from))" : "At \(clock(from)) on \(on)" }

  /// "In 10 min", "Now", "21:15", "Tomorrow 21:15", "Mon 21:15"
  func words(_ t: Date, _ zone: Calendar = .current) -> String {
    let left = from.timeIntervalSince(t)
    if left <= 0 { return "Now" }
    if left <= 3600 { return "In \(Int((left / 60).rounded(.up))) min" }
    let days = zone.dateComponents([.day], from: zone.startOfDay(for: t), to: zone.startOfDay(for: from)).day ?? 0
    if days == 0 { return clock(from, zone) }
    if days == 1 { return "Tomorrow \(clock(from, zone))" }
    let names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
    return "\(names[zone.component(.weekday, from: from) - 1]) \(clock(from, zone))"
  }
}

extension WristState {
  /// The reminder for the watch face: the soonest that has not been on for a while.
  func bell(_ t: Date) -> Bell? { bells.filter { $0.from.addingTimeInterval(Bell.after) > t }.min { $0.from < $1.from } }

  /// When the watch face has to be drawn anew: each minute of the last hour before a match, as it begins, and when the next one takes its place.
  func moments(from t: Date, most: Int = 120) -> [Date] {
    var l: Set<Date> = [t]
    for b in bells where b.from.addingTimeInterval(Bell.after) > t {
      for m in 0...60 { l.insert(b.from.addingTimeInterval(Double(-60 * m))) }
      l.insert(b.from.addingTimeInterval(Bell.after))
      if l.count > most * 2 { break }
    }
    // Midnight turns "Tomorrow" into the time alone.
    if let m = Calendar.current.date(byAdding: .day, value: 1, to: Calendar.current.startOfDay(for: t)) { l.insert(m) }
    return Array(l.filter { $0 >= t }.sorted().prefix(most))
  }
}
