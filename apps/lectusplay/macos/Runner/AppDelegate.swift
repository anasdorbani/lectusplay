import Cocoa
import FlutterMacOS

@main
class AppDelegate: FlutterAppDelegate {
  override func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
    return true
  }

  override func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool {
    return true
  }

  // lib/links.dart: lectusplay:// from a page of LectusPlay Home. One that starts the app waits until Dart asks for it.
  private var link: String?
  private var links: FlutterMethodChannel?

  func hear(_ messenger: FlutterBinaryMessenger) {
    links = FlutterMethodChannel(name: "lectusplay/links", binaryMessenger: messenger)
    links?.setMethodCallHandler { [weak self] _, result in
      result(self?.link)
      self?.link = nil
    }
  }

  override func application(_ application: NSApplication, open urls: [URL]) {
    guard let u = urls.first(where: { $0.scheme == "lectusplay" }) else { return }
    link = u.absoluteString
    // Dart answers true when it took it; before it runs nobody does.
    links?.invokeMethod("link", arguments: u.absoluteString) { [weak self] r in if r as? Bool == true { self?.link = nil } }
    mainFlutterWindow?.makeKeyAndOrderFront(nil)
  }
}
