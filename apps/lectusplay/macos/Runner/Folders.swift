import Cocoa
import FlutterMacOS

/// Folders with films. The sandbox lets the app into a folder only after the person chose it; the bookmark keeps that for the next start.
final class Folders {
  /// Stay open as long as the app runs.
  private static var opened: [URL] = []

  static func register(_ messenger: FlutterBinaryMessenger) {
    FlutterMethodChannel(name: "lectusplay/folder", binaryMessenger: messenger).setMethodCallHandler { call, result in
      switch call.method {
      case "choose": choose(call.arguments as? Bool ?? false, result)
      case "open": result((call.arguments as? String).flatMap(open))
      default: result(FlutterMethodNotImplemented)
      }
    }
  }

  private static func choose(_ write: Bool, _ result: @escaping FlutterResult) {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    panel.prompt = "Choose"
    panel.message = write ? "Folder for the backup" : "Folder with films"
    panel.canCreateDirectories = write
    let done: (NSApplication.ModalResponse) -> Void = { answer in
      guard answer == .OK, let url = panel.url else { return result(nil) }
      guard let mark = bookmark(url, write) else {
        return result(FlutterError(code: "folder", message: "macOS did not let LectusPlay keep this folder.", details: nil))
      }
      result(["path": url.path, "mark": mark])
    }
    if let window = NSApp.mainWindow { panel.beginSheetModal(for: window, completionHandler: done) } else { panel.begin(completionHandler: done) }
  }

  private static func bookmark(_ url: URL, _ write: Bool) -> String? {
    try? url.bookmarkData(options: write ? .withSecurityScope : [.withSecurityScope, .securityScopeAllowOnlyReadAccess], includingResourceValuesForKeys: nil, relativeTo: nil).base64EncodedString()
  }

  private static func open(_ mark: String) -> [String: String]? {
    var old = false
    guard let data = Data(base64Encoded: mark),
      let url = try? URL(resolvingBookmarkData: data, options: [.withSecurityScope, .withoutUI], relativeTo: nil, bookmarkDataIsStale: &old)
    else { return nil }
    if !opened.contains(url), url.startAccessingSecurityScopedResource() { opened.append(url) }
    return ["path": url.path, "mark": old ? bookmark(url, FileManager.default.isWritableFile(atPath: url.path)) ?? mark : mark]
  }
}
