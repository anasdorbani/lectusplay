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
    Away.one.register((contentViewController as! FlutterViewController).engine.binaryMessenger, (contentViewController as! FlutterViewController).registrar(forPlugin: "Away"))
    NetworkKind.register((contentViewController as! FlutterViewController).engine.binaryMessenger)
    (NSApp.delegate as? AppDelegate)?.hear((contentViewController as! FlutterViewController).engine.binaryMessenger)  // links
    FlutterMethodChannel(name: "lectusplay/small", binaryMessenger: (contentViewController as! FlutterViewController).engine.binaryMessenger).setMethodCallHandler { [weak self] call, answer in
      if call.method == "set" { self?.small(call.arguments as? Bool ?? false) }
      if call.method == "drag", let e = NSApp.currentEvent, e.type == .leftMouseDown || e.type == .leftMouseDragged { self?.performDrag(with: e) }
      answer(true)
    }
    super.awakeFromNib()
  }

  /// The small window over all others, also over an app on the whole screen. What it was before is kept, and comes back.
  private var large: NSRect?
  private var little = NSSize(width: 480, height: 270)
  private func small(_ on: Bool) {
    guard on == (large == nil) else { return }
    let buttons: [NSWindow.ButtonType] = [.closeButton, .miniaturizeButton, .zoomButton]
    if on {
      large = frame
      setFrameAutosaveName("")
      contentMinSize = NSSize(width: 240, height: 135)
      level = .floating
      collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
      styleMask.insert(.fullSizeContentView)
      for b in buttons { standardWindowButton(b)?.isHidden = true }
      let room = (screen ?? NSScreen.main)?.visibleFrame ?? frame
      setFrame(NSRect(x: room.maxX - little.width - 24, y: room.minY + 24, width: little.width, height: little.height), display: true, animate: true)
    } else if let was = large {
      little = frame.size
      large = nil
      level = .normal
      collectionBehavior = [.fullScreenPrimary]
      styleMask.remove(.fullSizeContentView)
      for b in buttons { standardWindowButton(b)?.isHidden = false }
      setFrame(was, display: true, animate: true)
      contentMinSize = NSSize(width: 1000, height: 640)
      setFrameAutosaveName("LectusPlay")
    }
  }
}
