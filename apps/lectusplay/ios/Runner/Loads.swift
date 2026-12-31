import Flutter
import Network
import UIKit

/// What lib/loads_net.dart needs of an iPhone or iPad: which network there is, a little more time after the app was left,
/// and files that lie ready somewhere, which the system fetches by itself while the app sleeps.
final class Loads: NSObject, URLSessionDownloadDelegate {
  static let one = Loads()
  private var line: FlutterMethodChannel?
  private let path = NWPathMonitor()
  private var kind = 1
  private var works = false
  private var time = UIBackgroundTaskIdentifier.invalid
  private var told = Date.distantPast
  /// The system waits for this when it woke the app for finished files.
  var done: (() -> Void)?

  private static let name = "app.lectusplay.loads"
  /// Files that came while nobody looked, each beside a note that says which it is.
  private lazy var inbox: URL = {
    let u = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("brought", isDirectory: true)
    try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
    Loads.keepOut(u)
    return u
  }()
  private lazy var session: URLSession = {
    let c = URLSessionConfiguration.background(withIdentifier: Loads.name)
    c.sessionSendsLaunchEvents = true
    c.timeoutIntervalForResource = 3 * 24 * 3600
    c.httpMaximumConnectionsPerHost = 1
    return URLSession(configuration: c, delegate: self, delegateQueue: .main)
  }()

  func register(_ messenger: FlutterBinaryMessenger) {
    let l = FlutterMethodChannel(name: "lectusplay/loads", binaryMessenger: messenger)
    line = l
    l.setMethodCallHandler { [weak self] call, result in self?.answer(call, result) }
    path.pathUpdateHandler = { [weak self] p in
      let k = p.status != .satisfied ? 0 : p.isExpensive || p.isConstrained ? 2 : 1
      DispatchQueue.main.async {
        guard let self, k != self.kind else { return }
        self.kind = k
        self.line?.invokeMethod("net", arguments: k)
      }
    }
    path.start(queue: .global(qos: .utility))
    NotificationCenter.default.addObserver(self, selector: #selector(left), name: UIApplication.didEnterBackgroundNotification, object: nil)
    NotificationCenter.default.addObserver(self, selector: #selector(back), name: UIApplication.willEnterForegroundNotification, object: nil)
  }

  private func answer(_ call: FlutterMethodCall, _ result: @escaping FlutterResult) {
    let a = call.arguments as? [String: Any] ?? [:]
    switch call.method {
    case "begin":
      if let p = call.arguments as? String {
        let u = URL(fileURLWithPath: p, isDirectory: true)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        Loads.keepOut(u)
      }
      let p = path.currentPath
      if p.status == .satisfied { kind = p.isExpensive || p.isConstrained ? 2 : 1 }
      result(kind)
    case "on": works = true; result(nil)
    case "off": works = false; end(); result(nil)
    case "hand": hand(a["files"] as? [[String: Any]] ?? [], wifiOnly: a["wifiOnly"] as? Bool ?? true); result(nil)
    case "drop":
      let id = call.arguments as? String
      session.getAllTasks { l in l.filter { Loads.note($0)["id"] as? String == id }.forEach { $0.cancel() } }
      result(nil)
    case "brought": brought(result)
    default: result(FlutterMethodNotImplemented)
    }
  }

  /// Films can be fetched again: they do not belong into a backup.
  private static func keepOut(_ u: URL) {
    var u = u, v = URLResourceValues()
    v.isExcludedFromBackup = true
    try? u.setResourceValues(v)
  }

  // ---- a little more time

  @objc private func left() {
    guard works, time == .invalid else { return }
    time = UIApplication.shared.beginBackgroundTask(withName: "Downloads") { [weak self] in self?.end() }
  }
  @objc private func back() { end() }
  private func end() {
    guard time != .invalid else { return }
    UIApplication.shared.endBackgroundTask(time)
    time = .invalid
  }

  // ---- files that the system fetches

  private func hand(_ files: [[String: Any]], wifiOnly: Bool) {
    for f in files {
      guard let id = f["id"] as? String, let url = URL(string: f["url"] as? String ?? "") else { continue }
      var q = URLRequest(url: url)
      for (k, v) in f["headers"] as? [String: String] ?? [:] { q.setValue(v, forHTTPHeaderField: k) }
      let have = (f["have"] as? NSNumber)?.int64Value ?? 0, tag = f["tag"] as? String ?? ""
      // Without a tag nobody knows whether it is still the same file: then all of it comes.
      if have > 0, !tag.isEmpty {
        q.setValue("bytes=\(have)-", forHTTPHeaderField: "Range")
        q.setValue(tag, forHTTPHeaderField: "If-Range")
      }
      q.allowsExpensiveNetworkAccess = !wifiOnly
      q.allowsConstrainedNetworkAccess = !wifiOnly
      let t = session.downloadTask(with: q)
      t.taskDescription = (try? JSONSerialization.data(withJSONObject: ["id": id, "have": have] as [String: Any])).flatMap { String(data: $0, encoding: .utf8) }
      t.resume()
    }
  }
  private static func note(_ t: URLSessionTask) -> [String: Any] {
    (try? JSONSerialization.jsonObject(with: Data((t.taskDescription ?? "").utf8))) as? [String: Any] ?? [:]
  }

  /// What came, and what is still on its way: "files" and "running".
  private func brought(_ result: @escaping FlutterResult) {
    session.getAllTasks { [inbox] l in
      let running: [[String: Any]] = l.filter { $0.state == .running }.compactMap { t in
        let n = Loads.note(t)
        guard let id = n["id"] as? String else { return nil }
        let all = (t.response as? HTTPURLResponse)?.statusCode == 200
        return ["id": id, "have": (all ? 0 : (n["have"] as? NSNumber)?.int64Value ?? 0) + t.countOfBytesReceived]
      }
      let names = (try? FileManager.default.contentsOfDirectory(at: inbox, includingPropertiesForKeys: nil)) ?? []
      let files: [[String: Any]] = names.filter { $0.pathExtension == "json" }.compactMap { u in
        guard let d = try? Data(contentsOf: u), var j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any] else { return nil }
        j["file"] = u.deletingPathExtension().appendingPathExtension("film").path
        return j
      }
      DispatchQueue.main.async { result(["files": files, "running": running]) }
    }
  }

  func urlSession(_ session: URLSession, downloadTask t: URLSessionDownloadTask, didFinishDownloadingTo at: URL) {
    guard let id = Loads.note(t)["id"] as? String, let r = t.response as? HTTPURLResponse else { return }
    let to = inbox.appendingPathComponent(UUID().uuidString)
    let j: [String: Any] = ["id": id, "code": r.statusCode, "range": r.value(forHTTPHeaderField: "Content-Range") ?? "", "tag": r.value(forHTTPHeaderField: "ETag") ?? r.value(forHTTPHeaderField: "Last-Modified") ?? ""]
    // The file is gone when this function ends. The note comes last: without it there is nothing.
    guard (try? FileManager.default.moveItem(at: at, to: to.appendingPathExtension("film"))) != nil, let d = try? JSONSerialization.data(withJSONObject: j) else { return }
    try? d.write(to: to.appendingPathExtension("json"), options: .atomic)
  }
  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
    guard Date().timeIntervalSince(told) > 1 else { return }
    told = Date()
    line?.invokeMethod("brought", arguments: nil)
  }
  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) { line?.invokeMethod("brought", arguments: nil) }
  func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
    done?()
    done = nil
  }
  /// The system started the app for this: with the session its news come.
  func woken(_ name: String, _ over: @escaping () -> Void) {
    guard name == Loads.name else { return over() }
    done = over
    _ = session
  }
}
