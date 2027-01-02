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
    place = Place(self)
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
  private var place: Place?
  private var large: NSRect?
  private var little = NSSize(width: 480, height: 270)
  private func small(_ on: Bool) {
    guard on == (large == nil) else { return }
    let buttons: [NSWindow.ButtonType] = [.closeButton, .miniaturizeButton, .zoomButton]
    if on {
      large = frame
      place?.rests = true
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
      place?.rests = false
    }
  }
}

/// The window opens as it was closed: the place, the size and the whole screen. The first time, and when that place is no good any more, in the middle.
/// Not what macOS keeps by itself: that knows nothing of the whole screen, and once kept the smallest window in a corner.
final class Place {
  /// The small window over the others is no place to open at.
  var rests = false
  private unowned let window: NSWindow
  private let kept: UserDefaults
  private var heard: [NSObjectProtocol] = []
  private var whole = false

  init(_ window: NSWindow, kept: UserDefaults = .standard) {
    self.window = window
    self.kept = kept
    kept.removeObject(forKey: "NSWindow Frame LectusPlay")
    let least = window.contentMinSize, room = NSScreen.main?.visibleFrame.size ?? NSSize(width: 1440, height: 900)
    window.setContentSize(NSSize(width: min(1440, max(least.width, room.width * 0.85)), height: min(900, max(least.height, room.height * 0.85))))
    window.center()
    if let s = kept.string(forKey: "window") { let r = NSRectFromString(s); if good(r) { window.setFrame(r, display: false) } }
    on(NSWindow.didMoveNotification) { $0.keep() }
    on(NSWindow.didResizeNotification) { $0.keep() }
    on(NSWindow.willEnterFullScreenNotification) { p in
      p.whole = true
      // Sometimes macOS does not do it, and tells only a delegate.
      DispatchQueue.main.asyncAfter(deadline: .now() + 10) { [weak p] in if let p, !p.window.styleMask.contains(.fullScreen) { p.whole = false } }
    }
    on(NSWindow.didEnterFullScreenNotification) { $0.asked = 5; $0.kept.set(true, forKey: "window whole") }
    on(NSWindow.didExitFullScreenNotification) { $0.whole = false; $0.kept.set(false, forKey: "window whole"); $0.keep() }
    // A window that closes may leave the whole screen on its way, and that is nobody's choice.
    on(NSWindow.willCloseNotification) { $0.heard.forEach(NotificationCenter.default.removeObserver); $0.heard = [] }
    if kept.bool(forKey: "window whole") {
      on(NSWindow.didBecomeKeyNotification) { $0.again() }
      on(NSWindow.didChangeOcclusionStateNotification) { $0.again() }
    }
  }
  /// Once, when the window is there to be seen. macOS leaves it out while it is busy with something else, so it is asked a few times.
  private var asked = 0
  private func again() {
    guard asked == 0, window.isVisible else { return }
    asked = 1
    ask()
  }
  private func ask() {
    DispatchQueue.main.asyncAfter(deadline: .now() + (asked == 1 ? 0 : 1.5)) { [weak self] in
      guard let self, !self.heard.isEmpty, !self.whole, !self.window.styleMask.contains(.fullScreen), self.window.isVisible, self.asked < 5 else { return }
      self.asked += 1
      self.window.toggleFullScreen(nil)
      self.ask()
    }
  }
  deinit { heard.forEach(NotificationCenter.default.removeObserver) }

  private func on(_ n: Notification.Name, _ then: @escaping (Place) -> Void) {
    heard.append(NotificationCenter.default.addObserver(forName: n, object: window, queue: nil) { [weak self] _ in if let self { then(self) } })
  }

  private func keep() {
    guard !rests, !whole, !window.styleMask.contains(.fullScreen), good(window.frame) else { return }
    kept.set(NSStringFromRect(window.frame), forKey: "window")
  }

  /// Large enough, and most of it on a screen that is there: one may have been unplugged.
  private func good(_ r: NSRect) -> Bool {
    let least = window.contentMinSize
    guard r.width >= least.width, r.height >= least.height else { return false }
    // The smallest window exactly in a corner: macOS puts it there when a screen goes away, nobody else does.
    let smallest = window.frameRect(forContentRect: NSRect(origin: .zero, size: least)).size
    if r.width <= smallest.width, r.height <= smallest.height, NSScreen.screens.contains(where: { $0.frame.origin == r.origin || $0.visibleFrame.origin == r.origin }) { return false }
    let seen = NSScreen.screens.map { $0.visibleFrame.intersection(r) }.reduce(0) { $0 + $1.width * $1.height }
    return seen > r.width * r.height * 0.5
  }
}
