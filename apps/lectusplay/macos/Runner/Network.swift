import Cocoa
import FlutterMacOS
import Network

/// Which network there is, for lib/loads_net.dart: 0 none, 1 one that is free, 2 one that costs, such as that of a phone.
final class NetworkKind {
  private static let path = NWPathMonitor()
  private static var kind = 1

  static func register(_ messenger: FlutterBinaryMessenger) {
    let line = FlutterMethodChannel(name: "lectusplay/loads", binaryMessenger: messenger)
    line.setMethodCallHandler { call, result in
      guard call.method == "begin" else { return result(FlutterMethodNotImplemented) }
      if let p = call.arguments as? String {
        // Films can be fetched again: they do not belong into a backup.
        var u = URL(fileURLWithPath: p, isDirectory: true), v = URLResourceValues()
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        v.isExcludedFromBackup = true
        try? u.setResourceValues(v)
      }
      result(kind)
    }
    path.pathUpdateHandler = { p in
      let k = p.status != .satisfied ? 0 : p.isExpensive || p.isConstrained ? 2 : 1
      DispatchQueue.main.async {
        guard k != kind else { return }
        kind = k
        line.invokeMethod("net", arguments: k)
      }
    }
    path.start(queue: .global(qos: .utility))
  }
}
