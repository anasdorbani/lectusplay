import Foundation

/// Made-up films and channels, for pictures: the app started with "-sample remote" shows them and asks nobody. Only in builds for testing.
@MainActor enum Sample {
  #if DEBUG
    nonisolated static let name = UserDefaults.standard.string(forKey: "sample")
  #else
    nonisolated static let name: String? = nil
  #endif

  static func day(_ h: Int, _ m: Int) -> Date { Calendar.current.date(from: DateComponents(year: 2027, month: 1, day: 1, hour: h, minute: m))! }
  static func state(live: Bool = false) -> WristState {
    var s = WristState()
    s.ready = true
    s.devices = [.init(id: "tv", name: "Living room", kind: "tv", sub: live ? "Harbour City v Northgate" : "Northlight", there: true, chosen: true), .init(id: "phone", name: "Your iPhone", kind: "phone", sub: "", there: true, chosen: false), .init(id: "b", name: "Bedroom", kind: "tv", sub: "", there: false, chosen: false), .init(id: "k", name: "Kitchen", kind: "cast", sub: "", there: true, chosen: false)]
    s.now = live ? .init(title: "Harbour City v Northgate", sub: "Pitch One", live: true, paused: false, at: 6420, length: 7200, told: day(20, 47)) : .init(title: "Northlight", sub: "", live: false, paused: false, at: 3660, length: 6540, told: day(22, 10))
    s.on = [("a", "Pitch One", "Harbour City v Northgate", day(19, 0), day(21, 0)), ("b", "Channel Nine", "The Far Tide", day(20, 10), day(21, 10)), ("c", "Newsroom 24", "World in Brief", day(20, 35), day(21, 5)), ("d", "Green Planet", "Slow Rivers", day(20, 30), day(21, 30))].map { .init(id: $0.0, name: $0.1, shows: [.init(name: $0.2, from: $0.3, to: $0.4)]) }
    s.bells = [.init(id: "m1", title: "Lakeside v Eastferry", one: "LA", two: "EA", oneColor: "#2E4A8C", twoColor: "#A93B52", channel: "a", on: "Pitch One", from: day(21, 15))]
    return s
  }

  static func show(_ what: String, _ m: Model) {
    let live = ["live", "onnow", "channel"].contains(what)
    m.state = state(live: live)
    m.clock = { day(live || ["nothing", "away", "nofav"].contains(what) ? 20 : 22, live || ["nothing", "away", "nofav"].contains(what) ? 47 : 10) }
    switch what {
    case "onnow": m.page = 1
    case "channel": m.page = 1; m.path = ["a"]
    case "nofav": m.state.on = []; m.page = 1
    case "nothing": m.state.now = nil; m.state.resume = .init(id: "x", title: "Northlight", sub: "48 min left")
    case "away": m.state.now = nil; m.state.devices[0].there = false
    case "volume": m.turning = 1
    case "first": m.state.ready = false
    default: break
    }
  }
}
