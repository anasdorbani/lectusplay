import Cocoa
import FlutterMacOS

class MainFlutterWindow: NSWindow {
  override func awakeFromNib() {
    contentViewController = FlutterViewController()
    // Black up to the top edge, like the pages. Never so small that a computer gets the layout of a tablet.
    appearance = NSAppearance(named: .darkAqua)
    titlebarAppearsTransparent = true
    titleVisibility = .hidden
    backgroundColor = .black
    contentMinSize = NSSize(width: 1000, height: 640)
    let room = NSScreen.main?.visibleFrame.size ?? NSSize(width: 1440, height: 900)
    setContentSize(NSSize(width: min(1440, max(1000, room.width * 0.85)), height: min(900, max(640, room.height * 0.85))))
    center()
    setFrameAutosaveName("LectusPlay")  // opens where it was closed
    RegisterGeneratedPlugins(registry: contentViewController as! FlutterViewController)
    Folders.register((contentViewController as! FlutterViewController).engine.binaryMessenger)
    Playing.register((contentViewController as! FlutterViewController).engine.binaryMessenger)
    NetworkKind.register((contentViewController as! FlutterViewController).engine.binaryMessenger)
    (NSApp.delegate as? AppDelegate)?.hear((contentViewController as! FlutterViewController).engine.binaryMessenger)  // links
    super.awakeFromNib()
  }
}
