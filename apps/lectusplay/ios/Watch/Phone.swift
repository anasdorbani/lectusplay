import WatchConnectivity
import WidgetKit
import WatchKit

/// The way to the phone.
@MainActor final class Phone: NSObject, WCSessionDelegate {
  static let one = Phone()
  private var session: WCSession { WCSession.default }
  private var tasks: [WKWatchConnectivityRefreshBackgroundTask] = []

  func begin() {
    let m = Model.shared
    m.state = Kept.state()
    m.kept = { o in
      let before = Kept.state().bells
      Kept.save(o)
      if WristState(o).bells != before { WidgetCenter.shared.reloadAllTimelines() }
    }
    m.send = { [weak self] a in await self?.ask(a) }
    StartChannel.run = { id in tapped(await m.watch(id)) }
    session.delegate = self
    session.activate()
  }

  /// A press as the app opens comes before the way is there.
  private func there() async -> Bool {
    for _ in 0..<30 {
      if session.activationState == .activated, session.isReachable { return true }
      try? await Task.sleep(nanoseconds: 100_000_000)
    }
    return false
  }

  private func ask(_ a: Ask) async -> Answer? {
    guard await there() else { return nil }
    return await withCheckedContinuation { c in
      session.sendMessage(["do": a.json], replyHandler: { r in
        c.resume(returning: (r["answer"] as? String).flatMap(Answer.init(json:)))
      }, errorHandler: { _ in c.resume(returning: nil) })
    }
  }

  func wait(for task: WKWatchConnectivityRefreshBackgroundTask) { tasks.append(task); rest() }
  private func rest() {
    guard session.activationState == .activated, !session.hasContentPending else { return }
    tasks.forEach { $0.setTaskCompletedWithSnapshot(false) }
    tasks = []
  }

  nonisolated private func came(_ o: [String: Any]) {
    let text = o["state"] as? String
    Task { @MainActor in
      if let s = text.flatMap(parsed) { Model.shared.take(s) }
      rest()
    }
  }
  nonisolated func session(_ session: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: Error?) { came(session.receivedApplicationContext) }
  nonisolated func session(_ session: WCSession, didReceiveApplicationContext o: [String: Any]) { came(o) }
  nonisolated func session(_ session: WCSession, didReceiveUserInfo o: [String: Any] = [:]) { came(o) }
  nonisolated func session(_ session: WCSession, didReceiveMessage o: [String: Any]) { came(o) }
  nonisolated func sessionReachabilityDidChange(_ session: WCSession) {
    guard session.isReachable else { return }
    Task { @MainActor in if Model.shared.alone { Model.shared.press("look") } }
  }
}
