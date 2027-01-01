import Flutter
import UIKit
import UniformTypeIdentifiers

/// A folder for the backups, also in iCloud Drive (lib/pick.dart). iOS lets the app into it only after the person chose it; the bookmark keeps that for the next start.
final class Places: NSObject, UIDocumentPickerDelegate {
  static let one = Places()
  private var waits: FlutterResult?
  /// Stay open as long as the app runs.
  private var opened: [URL] = []

  func register(_ messenger: FlutterBinaryMessenger) {
    FlutterMethodChannel(name: "lectusplay/folder", binaryMessenger: messenger).setMethodCallHandler { [weak self] call, result in
      switch call.method {
      case "choose": self?.choose(result)
      case "open": result((call.arguments as? String).flatMap { self?.open($0) })
      default: result(FlutterMethodNotImplemented)
      }
    }
  }

  private func choose(_ result: @escaping FlutterResult) {
    waits?(nil)
    guard var top = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first?.rootViewController else { return result(nil) }
    while let next = top.presentedViewController { top = next }
    waits = result
    let p = UIDocumentPickerViewController(forOpeningContentTypes: [.folder])
    p.delegate = self
    top.present(p, animated: true)
  }

  func documentPickerWasCancelled(_ p: UIDocumentPickerViewController) { answer(nil) }
  func documentPicker(_ p: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    guard let url = urls.first, enter(url), let mark = bookmark(url) else {
      return answer(FlutterError(code: "folder", message: "iOS did not let LectusPlay keep this folder.", details: nil))
    }
    answer(["path": url.path, "mark": mark])
  }
  private func answer(_ a: Any?) { waits?(a); waits = nil }

  private func enter(_ url: URL) -> Bool {
    if opened.contains(url) { return true }
    guard url.startAccessingSecurityScopedResource() else { return false }
    opened.append(url)
    return true
  }
  private func bookmark(_ url: URL) -> String? { try? url.bookmarkData().base64EncodedString() }

  private func open(_ mark: String) -> [String: String]? {
    var old = false
    guard let data = Data(base64Encoded: mark), let url = try? URL(resolvingBookmarkData: data, options: .withoutUI, relativeTo: nil, bookmarkDataIsStale: &old), enter(url) else { return nil }
    return ["path": url.path, "mark": old ? bookmark(url) ?? mark : mark]
  }
}
