import Foundation

/// The way to the TV: where it is and what opens it. Stays on the phone, in the Keychain.
struct Road: Codable, Equatable {
  var host: String
  var port: Int
  var pass, name: String
}

/// Does what the watch asks on the TV, without the rest of the app: the calls of the phone remote (Handset.java), as in lib/tv_link.dart.
struct TVHand {
  /// Sends words to the TV and gives back the status and the answer. Throws when nobody answers.
  var post: (_ path: String, _ what: [String: Any]) async throws -> (Int, Data)
  var wait: (Double) async -> Void = { s in try? await Task.sleep(nanoseconds: UInt64(s * 1_000_000_000)) }
  var clock: () -> Date = { Date() }

  struct Said: Error { var words: String; var away = false; var closed = false }

  /// The TV no longer knows this phone: the way there is to be forgotten.
  struct Done { var answer: Answer; var forget = false }

  private func ask(_ path: String, _ what: [String: Any] = [:]) async throws -> Data {
    let status: Int, data: Data
    do { (status, data) = try await post(path, what) } catch { throw Said(words: "The TV does not answer. Is LectusPlay open there?", away: true) }
    if status == 200 { return data }
    if status == 403 { throw Said(words: "Connect your phone to the TV again.", closed: true) }
    throw Said(words: String(data: data, encoding: .utf8) ?? "That did not work. Try again.")
  }
  private func object(_ path: String, _ what: [String: Any] = [:]) async throws -> [String: Any] {
    guard let o = (try? JSONSerialization.jsonObject(with: try await ask(path, what))) as? [String: Any] else { throw Said(words: "The TV does not answer. Is LectusPlay open there?", away: true) }
    return o
  }

  func run(_ a: Ask, _ state: [String: Any]) async -> Done {
    do {
      var said = ""
      if let b = try await body(a, state) { said = String(data: try await ask("/do", b), encoding: .utf8) ?? "" }
      if ["watch", "resume", "next", "before"].contains(a.what) { await wait(0.8) } else if ["pause", "back", "on"].contains(a.what) { await wait(0.25) }
      let tv = try await object("/state")
      if said.isEmpty, ["louder", "quieter"].contains(a.what), (tv["vol"] as? NSNumber)?.boolValue == false { said = "This TV does not let apps change the volume." }
      var going: [String: Any]?
      if tv["now"] as? [String: Any] == nil, tv["last"] != nil { going = (try? await object("/home"))?["going"].flatMap { ($0 as? [[String: Any]])?.first } }
      return Done(answer: Answer(ok: said.isEmpty, said: said, state: Self.merged(tv, going, into: state, clock())))
    } catch let e as Said {
      return Done(answer: Answer(ok: false, said: e.words, state: e.away || e.closed ? Self.away(state) : state), forget: e.closed)
    } catch {
      return Done(answer: Answer(ok: false, said: "That did not work. Try again.", state: state))
    }
  }

  /// What is sent to /do; nil when it only looks.
  private func body(_ a: Ask, _ state: [String: Any]) async throws -> [String: Any]? {
    func key(_ k: String) -> [String: Any] { ["what": "key", "key": k] }
    switch a.what {
    case "pause": return key("playpause")
    case "louder", "quieter": return key(a.what)
    case "next": return key("next")
    case "before": return key("prev")
    case "back", "on":
      guard let n = WristState(state).now, !n.live, n.length > 0 else { return key(a.what == "on" ? "fwd" : "rew") }
      return ["what": "seek", "to": Int(min(n.length, max(0, n.place(clock()) + (a.what == "on" ? 10 : -10))))]
    case "resume": return ["what": "resume", "key": a.id]
    case "watch":
      guard let name = WristState(state).channel(a.id)?.name, !name.isEmpty else { throw Said(words: "This channel is no longer among your favourites.") }
      let found = try await object("/find", ["q": name])
      let l = (found["groups"] as? [[String: Any]] ?? []).flatMap { $0["items"] as? [[String: Any]] ?? [] }.filter { ($0["live"] as? NSNumber)?.boolValue == true }
      func title(_ i: [String: Any]) -> String { i["title"] as? String ?? "" }
      guard let hit = l.first(where: { title($0) == name }) ?? l.first(where: { title($0).caseInsensitiveCompare(name) == .orderedSame }), let k = hit["key"] as? String else { throw Said(words: "\(name) is not on this TV.") }
      return ["what": "play", "key": k]
    default: return nil
    }
  }

  // ---- the state, as JSON, so that nothing in it is lost on the way

  private static func device(_ state: [String: Any], _ change: (inout [String: Any]) -> Void) -> [String: Any] {
    var s = state
    s["devices"] = (state["devices"] as? [[String: Any]] ?? []).map { d in
      var d = d
      if d["id"] as? String == "tv" { change(&d) }
      return d
    }
    return s
  }

  static func away(_ state: [String: Any]) -> [String: Any] {
    var s = device(state) { $0["there"] = false; $0["sub"] = "" }
    s["now"] = nil
    return s
  }

  /// What the TV says (`/state`) and what could go on there (the first of `/home`) put into the state.
  static func merged(_ tv: [String: Any], _ going: [String: Any]?, into state: [String: Any], _ t: Date) -> [String: Any] {
    var s = state
    let told = Int((t.timeIntervalSince1970 * 1000).rounded())
    var title = ""
    if let n = tv["now"] as? [String: Any] {
      title = n["title"] as? String ?? ""
      let under = n["sub"] as? String ?? "", live = (n["live"] as? NSNumber)?.boolValue ?? false, paused = (n["paused"] as? NSNumber)?.boolValue ?? false
      var o: [String: Any] = ["title": title, "sub": under, "live": live, "paused": paused, "told": told]
      if live {
        // The TV names the channel first and then "The programme, until 21:00"; on the wrist the programme is the large one.
        let here = WristState(state).on.first { $0.name == title }, show = here?.show(t)
        let named = under.range(of: #", until \d\d:\d\d$"#, options: .regularExpression).map { String(under[..<$0.lowerBound]) } ?? under
        o["title"] = show?.name ?? (named.isEmpty ? title : named)
        o["sub"] = show == nil && named.isEmpty ? "" : title
        if let p = show { o["at"] = Int(t.timeIntervalSince(p.from)); o["length"] = Int(p.to.timeIntervalSince(p.from)) }
        title = o["title"] as? String ?? title
      } else {
        o["at"] = (n["pos"] as? NSNumber)?.intValue ?? 0
        if let l = (n["len"] as? NSNumber)?.intValue, l > 0 { o["length"] = l }
      }
      s["now"] = o
    } else { s["now"] = nil }
    s["resume"] = nil
    if let g = going, let k = g["key"] as? String { s["resume"] = ["id": k, "title": g["title"] as? String ?? "", "sub": g["sub"] as? String ?? ""] }
    return device(s) { $0["there"] = true; $0["sub"] = title }
  }

  /// Another device is chosen; what played on the one before says nothing about it.
  static func choosing(_ id: String, _ state: [String: Any]) -> [String: Any]? {
    guard let l = state["devices"] as? [[String: Any]], l.contains(where: { $0["id"] as? String == id }) else { return nil }
    let was = WristState(state).chosen?.id
    var s = state
    s["devices"] = l.map { d in var d = d; d["chosen"] = d["id"] as? String == id; return d }
    if was != id { s["now"] = nil; s["resume"] = nil }
    return s
  }
}
