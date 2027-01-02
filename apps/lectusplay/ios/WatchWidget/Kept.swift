import Foundation

/// The last state, where the app and its widget both find it.
enum Kept {
  static let group = "group.app.lectusplay.player.watch"
  private static let box = UserDefaults(suiteName: group) ?? .standard
  static func save(_ o: [String: Any]) { box.set(written(o), forKey: "state") }
  static func state() -> WristState { box.string(forKey: "state").flatMap(WristState.init(json:)) ?? WristState() }
}
