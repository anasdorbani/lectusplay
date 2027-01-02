import Flutter
import Security
import UIKit
import WatchConnectivity

/// The phone's side of the Apple Watch (docs/watch.md). iOS starts the app in the background when the watch asks something, without a window and without Flutter:
/// then this answers by itself. It knows the last state and the way to the TV. The pass of the TV stays in the Keychain of this phone.
@MainActor final class Hand: NSObject, WCSessionDelegate {
  static let one = Hand()

  private var channel: FlutterMethodChannel?
  private var state: [String: Any] = [:]
  private var road: Road?
  /// The device chosen on the watch. It counts until another TV is linked, also when Flutter starts later and does not know of it.
  private var picked = ""
  private var line: Task<Void, Never>?

  private let box: URLSession = {
    let c = URLSessionConfiguration.ephemeral
    c.timeoutIntervalForRequest = 5
    c.connectionProxyDictionary = [:]
    c.httpCookieStorage = nil
    c.waitsForConnectivity = false
    return URLSession(configuration: c, delegate: Straight(), delegateQueue: nil)
  }()

  /// At the start of the app, also of one without a window.
  func begin() {
    guard WCSession.isSupported() else { return }
    let kept = Self.read()
    state = kept?["state"] as? [String: Any] ?? [:]
    picked = kept?["picked"] as? String ?? ""
    // The Keychain outlives an app that was deleted, its files do not: what an earlier one left there is not used.
    if kept == nil { Safe.forget() } else { road = Safe.road() }
    WCSession.default.delegate = self
    WCSession.default.activate()
  }

  func register(_ messenger: FlutterBinaryMessenger) {
    let c = FlutterMethodChannel(name: "lectusplay/watch", binaryMessenger: messenger)
    channel = c
    c.setMethodCallHandler { [weak self] call, result in
      switch call.method {
      case "state": if let s = (call.arguments as? String).flatMap(parsed) { self?.came(s) }; result(nil)
      case "link": self?.link(call.arguments as? [String: Any]); result(nil)
      default: result(FlutterMethodNotImplemented)
      }
    }
  }

  // ---- from Flutter

  private func came(_ new: [String: Any]) {
    var s = new
    if !picked.isEmpty, let p = TVHand.choosing(picked, s) { s = p }
    // What the TV itself said last is kept where Flutter is not connected to it.
    if road != nil, tvChosen(s), s["now"] == nil, tvChosen(state) {
      s["now"] = state["now"]
      if s["resume"] == nil { s["resume"] = state["resume"] }
      if let old = (state["devices"] as? [[String: Any]])?.first(where: { $0["id"] as? String == "tv" }), let l = s["devices"] as? [[String: Any]] {
        s["devices"] = l.map { d in var d = d; if d["id"] as? String == "tv" { d["sub"] = old["sub"]; d["there"] = old["there"] }; return d }
      }
    }
    keep(s, push: true)
  }

  private func link(_ o: [String: Any]?) {
    guard let o, let host = o["host"] as? String, let pass = o["pass"] as? String, !host.isEmpty, !pass.isEmpty else { road = nil; Safe.forget(); return }
    let r = Road(host: host, port: (o["port"] as? NSNumber)?.intValue ?? 8090, pass: pass, name: o["name"] as? String ?? "")
    guard r != road else { return }
    road = r
    Safe.keep(r)
    picked = ""
    write()
  }

  // ---- to the watch

  private func keep(_ s: [String: Any], push: Bool) {
    guard written(s) != written(state) else { return }
    let bells = WristState(state).bells
    state = s
    write()
    guard push, WCSession.default.activationState == .activated, WCSession.default.isPaired, WCSession.default.isWatchAppInstalled else { return }
    let o = ["state": written(s)]
    try? WCSession.default.updateApplicationContext(o)
    if WCSession.default.isReachable { WCSession.default.sendMessage(o, replyHandler: nil) { _ in } }
    // Only reminders are on the watch face: it wakes the watch for nothing else.
    if WristState(s).bells != bells, WCSession.default.isComplicationEnabled { WCSession.default.transferCurrentComplicationUserInfo(o) }
  }

  private func tvChosen(_ s: [String: Any]) -> Bool { WristState(s).chosen?.id == "tv" }

  private func answer(_ a: Ask) async -> Answer {
    if a.what == "device" {
      guard let s = TVHand.choosing(a.id, state) else { return Answer(ok: false, said: "This device is no longer there.", state: state) }
      picked = a.id
      keep(s, push: false)
      write()
      let told = await flutter(a)
      if tvChosen(state), road != nil { return await tv(Ask("look")) }
      return told ?? Answer(ok: true, state: state)
    }
    if road != nil, tvChosen(state) { return await tv(a) }
    if let r = await flutter(a) { return r }
    // Without Flutter nothing plays on this phone, whatever it said last.
    if channel == nil, WristState(state).chosen?.kind == "phone", state["now"] != nil { var s = state; s["now"] = nil; keep(s, push: false) }
    return Answer(ok: a.what == "look", said: a.what == "look" ? "" : "Open LectusPlay on your iPhone.", state: state)
  }

  private func tv(_ a: Ask) async -> Answer {
    guard let r = road else { return Answer(ok: false, said: "Connect your phone to the TV again.", state: state) }
    let hand = TVHand(post: { [box] path, what in
      var q = URLRequest(url: URL(string: "http://\(r.host):\(r.port)\(path)")!)
      q.httpMethod = "POST"
      q.httpBody = try JSONSerialization.data(withJSONObject: what)
      q.setValue("application/json", forHTTPHeaderField: "Content-Type")
      q.setValue(r.pass, forHTTPHeaderField: "x-pass")
      q.setValue("LectusPlay iPhone", forHTTPHeaderField: "User-Agent")
      let (data, answer) = try await box.data(for: q)
      return ((answer as? HTTPURLResponse)?.statusCode ?? 0, data)
    })
    let done = await hand.run(a, state)
    if done.forget, road == r { road = nil; Safe.forget() }
    // Flutter may have sent something newer meanwhile; of the TV's answer only what is about the TV counts then.
    if let s = done.answer.state {
      var n = state
      if tvChosen(n) { for k in ["now", "resume", "devices"] { n[k] = s[k] } }
      keep(n, push: false)
    }
    return Answer(ok: done.answer.ok, said: done.answer.said, state: state)
  }

  /// What only the app itself can do; nil when it does not run or does not answer.
  private func flutter(_ a: Ask) async -> Answer? {
    guard let channel else { return nil }
    let text: String? = await withCheckedContinuation { c in
      var open = true
      func end(_ s: String?) { if open { open = false; c.resume(returning: s) } }
      channel.invokeMethod("do", arguments: a.json) { end($0 as? String) }
      DispatchQueue.main.asyncAfter(deadline: .now() + 8) { end(nil) }
    }
    guard let r = text.flatMap(Answer.init(json:)) else { return nil }
    if let s = r.state { came(s) }
    return Answer(ok: r.ok, said: r.said, state: state)
  }

  /// One after the other, so that nothing arrives at the TV out of order. iOS lets the app finish what it began.
  private func queue(_ a: Ask, _ reply: @escaping ([String: Any]) -> Void) {
    let before = line
    var rest = UIBackgroundTaskIdentifier.invalid
    rest = UIApplication.shared.beginBackgroundTask { UIApplication.shared.endBackgroundTask(rest); rest = .invalid }
    line = Task {
      await before?.value
      reply(["answer": await answer(a).json])
      if rest != .invalid { UIApplication.shared.endBackgroundTask(rest); rest = .invalid }
    }
  }

  nonisolated func session(_ session: WCSession, didReceiveMessage o: [String: Any], replyHandler: @escaping ([String: Any]) -> Void) {
    let a = (o["do"] as? String).flatMap(Ask.init(json:))
    Task { @MainActor in if let a { queue(a, replyHandler) } else { replyHandler(["answer": Answer(ok: false, said: "Not understood").json]) } }
  }
  nonisolated func session(_ session: WCSession, activationDidCompleteWith s: WCSessionActivationState, error: Error?) { again() }
  nonisolated func sessionDidBecomeInactive(_ session: WCSession) {}
  nonisolated func sessionDidDeactivate(_ session: WCSession) { session.activate() } // another watch is worn now
  nonisolated func sessionWatchStateDidChange(_ session: WCSession) { again() }

  /// A watch that was just set up gets what there is.
  nonisolated private func again() {
    Task { @MainActor in
      guard !state.isEmpty, WCSession.default.activationState == .activated, WCSession.default.isWatchAppInstalled else { return }
      try? WCSession.default.updateApplicationContext(["state": written(state)])
    }
  }

  // ---- the last state, in a file that only this phone can read once it was unlocked after its start

  private static var file: URL? {
    guard let d = try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true) else { return nil }
    return d.appendingPathComponent("watch.json")
  }
  private static func read() -> [String: Any]? { file.flatMap { try? String(contentsOf: $0, encoding: .utf8) }.flatMap(parsed) }
  private func write() {
    guard var f = Self.file else { return }
    try? Data(written(["state": state, "picked": picked]).utf8).write(to: f, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    var v = URLResourceValues()
    v.isExcludedFromBackup = true
    try? f.setResourceValues(v)
  }
}

/// The TV is asked directly; an answer that sends the pass elsewhere is not followed.
private final class Straight: NSObject, URLSessionTaskDelegate {
  func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) { completionHandler(nil) }
}

/// The way to the TV in the Keychain: only on this phone, in no backup, and readable while the phone is locked, as the watch asks then.
private enum Safe {
  private static let place: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "app.lectusplay.watch", kSecAttrAccount as String: "tv"]
  static func keep(_ r: Road) {
    guard let d = try? JSONEncoder().encode(r) else { return }
    SecItemDelete(place as CFDictionary)
    SecItemAdd(place.merging([kSecValueData as String: d, kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 } as CFDictionary, nil)
  }
  static func road() -> Road? {
    var r: CFTypeRef?
    guard SecItemCopyMatching(place.merging([kSecReturnData as String: true]) { $1 } as CFDictionary, &r) == errSecSuccess, let d = r as? Data else { return nil }
    return try? JSONDecoder().decode(Road.self, from: d)
  }
  static func forget() { SecItemDelete(place as CFDictionary) }
}
