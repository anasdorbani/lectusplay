import SwiftUI

/// What the pages show, and the presses. How it reaches the phone is plugged in (Phone.swift), so the pages can be drawn without one.
@MainActor final class Model: ObservableObject {
  static let shared = Model()

  @Published var state = WristState()
  /// One short sentence, for a moment.
  @Published var said = ""
  /// The phone cannot be asked.
  @Published var alone = false
  @Published var busy = false
  /// 1 louder, -1 quieter, while the crown turns.
  @Published var turning = 0
  @Published var page = 0
  @Published var path: [String] = []

  /// Another clock, for drawings.
  var clock: (() -> Date)?
  func time(_ t: Date = Date()) -> Date { clock?() ?? t }

  /// Sends a question and gives back the answer; nil when the phone is out of reach.
  var send: ((Ask) async -> Answer?)?
  var kept: (([String: Any]) -> Void)?

  private var waiting = 0, turn = 0, word = 0

  func take(_ o: [String: Any]) {
    let s = WristState(o)
    if s != state { state = s }
    kept?(o)
  }

  @discardableResult func ask(_ a: Ask) async -> Bool {
    guard let send else { return false }
    let before = state
    state = state.after(a, time())
    waiting += 1
    if a.what != "look" { busy = true }
    let r = await send(a)
    waiting -= 1
    if waiting == 0 { busy = false }
    guard let r else {
      alone = true
      if a.what != "look" { state = before; say("Your iPhone is out of reach.") }
      return false
    }
    alone = false
    // Something was pressed meanwhile: the answer to that one is the newer.
    if waiting == 0, let o = r.state { take(o) } else if !r.ok, waiting == 0 { state = before }
    if !r.said.isEmpty, a.what != "look" { say(r.said) }
    return r.ok
  }

  func press(_ what: String, _ id: String = "") { Task { await ask(Ask(what, id)) } }

  /// Starts a channel on the chosen device; then the remote is in front.
  func watch(_ id: String) async -> Bool {
    guard await ask(Ask("watch", id)) else { return false }
    path = []; page = 0
    return true
  }

  /// One step of the crown. Those that come faster than the phone answers are dropped, so the sound never runs on.
  func crown(_ up: Bool) {
    turning = up ? 1 : -1
    turn += 1
    let mine = turn
    Task { try? await Task.sleep(nanoseconds: 1_200_000_000); if mine == turn { turning = 0 } }
    guard waiting < 3 else { return }
    press(up ? "louder" : "quieter")
  }

  func say(_ s: String) {
    said = s; word += 1
    let mine = word
    Task { try? await Task.sleep(nanoseconds: 3_500_000_000); if mine == word { said = "" } }
  }

  /// "Watch on TV"; nil where nothing can be started from here, as on a phone in a pocket.
  var start: String? {
    guard let d = state.chosen else { return nil }
    return d.kind == "phone" ? nil : d.kind == "tv" ? "Watch on TV" : "Watch on \(d.name)"
  }
}
