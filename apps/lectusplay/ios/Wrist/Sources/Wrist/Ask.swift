import Foundation

/// What the watch asks of the phone.
struct Ask: Equatable {
  var what: String
  var id = ""
  init(_ what: String, _ id: String = "") { self.what = what; self.id = id }
  init?(json: String) {
    guard let o = parsed(json), let w = o["do"] as? String else { return nil }
    self.init(w, o["id"] as? String ?? "")
  }
  var json: String { written(id.isEmpty ? ["do": what] : ["do": what, "id": id]) }
}

/// What came back.
struct Answer {
  var ok: Bool
  var said: String
  var state: [String: Any]?
  init(ok: Bool, said: String = "", state: [String: Any]? = nil) { self.ok = ok; self.said = said; self.state = state }
  init?(json: String) {
    guard let o = parsed(json) else { return nil }
    self.init(ok: (o["ok"] as? NSNumber)?.boolValue ?? false, said: o["said"] as? String ?? "", state: o["state"] as? [String: Any])
  }
  var json: String {
    var o: [String: Any] = ["ok": ok, "said": said]
    if let s = state { o["state"] = s }
    return written(o)
  }
}

extension WristState {
  /// How it looks at once after a press, before the phone has answered.
  func after(_ a: Ask, _ t: Date) -> WristState {
    var s = self
    switch a.what {
    case "pause":
      guard var n = now else { return s }
      n.at = n.place(t); n.told = t; n.paused.toggle(); s.now = n
    case "back", "on":
      guard var n = now, !n.live, n.length > 0 else { return s }
      n.at = min(n.length, max(0, n.place(t) + (a.what == "on" ? 10 : -10))); n.told = t; s.now = n
    case "device":
      guard devices.contains(where: { $0.id == a.id }) else { return s }
      for i in s.devices.indices { s.devices[i].chosen = s.devices[i].id == a.id }
      if chosen?.id != a.id { s.now = nil; s.resume = nil }
    default: break
    }
    return s
  }
}
