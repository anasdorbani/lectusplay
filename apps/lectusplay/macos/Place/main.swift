import Cocoa

// How the window opens and what it remembers, without the app: apps/pack/window.sh
setvbuf(stdout, nil, _IONBF, 0)
var wrong = 0
func check(_ what: String, _ ok: Bool, _ w: NSWindow) { print(ok ? "ok   " : "WRONG", what, NSStringFromRect(w.frame)); if !ok { wrong += 1 } }
func wait(_ s: Double, until done: () -> Bool = { false }) { let end = Date().addingTimeInterval(s); while Date() < end, !done() { RunLoop.main.run(until: Date().addingTimeInterval(0.05)) } }
let whole = CommandLine.arguments.contains("whole")           // also the whole screen: that takes over the computer for a moment
let app = NSApplication.shared
app.setActivationPolicy(whole ? .regular : .prohibited)
let name = "lectusplay.window.test", kept = UserDefaults(suiteName: name)!
kept.removePersistentDomain(forName: name)
var places: [Place] = []
func open() -> NSWindow {
  let w = NSWindow(contentRect: NSRect(x: 335, y: 390, width: 800, height: 600), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: true)
  w.isReleasedWhenClosed = false
  w.contentView = NSView(frame: .zero)
  w.contentMinSize = NSSize(width: 700, height: 500)          // the screen of a computer of GitHub is small
  places.append(Place(w, kept: kept))
  return w
}
let room = NSScreen.main!.visibleFrame
func middle(_ w: NSWindow) -> Bool { abs(w.frame.midX - room.midX) < 2 && w.frame.minX > room.minX && w.frame.width > 700 }

var w = open()
check("the first time in the middle", middle(w), w)
let there = NSRect(x: room.minX + 30, y: room.minY + 40, width: 760, height: 600)
w.setFrame(there, display: false); wait(0.2); w.close()
w = open()
check("where it was closed", w.frame == there, w); w.close()
w = open(); places.last!.rests = true; w.setFrame(NSRect(x: 5, y: 5, width: 720, height: 560), display: false); wait(0.2); w.close()
w = open()
check("not where the small one was", w.frame == there, w); w.close()
let corner = NSRect(origin: NSScreen.main!.frame.origin, size: w.frameRect(forContentRect: NSRect(origin: .zero, size: w.contentMinSize)).size)
w = open(); w.setFrame(corner, display: false); wait(0.2); w.close()
w = open()
check("not in the corner where macOS had put it", w.frame == there, w); w.close()
for (what, r) in [("the smallest in the corner", corner), ("too small", NSRect(x: 0, y: 0, width: 300, height: 200)), ("on a screen that is gone", NSRect(x: room.maxX + 3000, y: 0, width: 900, height: 700)), ("nothing", NSRect.zero)] {
  kept.set(NSStringFromRect(r), forKey: "window"); w = open()
  check("in the middle instead of \(what)", middle(w), w); w.close()
}
if whole {
  kept.set(NSStringFromRect(there), forKey: "window")
  w = open(); app.activate(ignoringOtherApps: true); w.makeKeyAndOrderFront(nil); wait(1)
  check("no whole screen by itself", !w.styleMask.contains(.fullScreen), w)
  w.toggleFullScreen(nil); wait(8) { kept.bool(forKey: "window whole") }
  check("the whole screen is remembered", kept.bool(forKey: "window whole") && kept.string(forKey: "window") == NSStringFromRect(there), w)
  w.close(); wait(2)
  w = open(); w.makeKeyAndOrderFront(nil); wait(8) { w.styleMask.contains(.fullScreen) }; wait(2)
  check("and opens so", w.styleMask.contains(.fullScreen), w)
  w.toggleFullScreen(nil); wait(8) { !kept.bool(forKey: "window whole") }; wait(1)
  check("out of it, back to its place", !w.styleMask.contains(.fullScreen) && w.frame == there, w)
  w.close(); w = open()
  check("and the next time there", w.frame == there && !kept.bool(forKey: "window whole"), w)
}
kept.removePersistentDomain(forName: name)
print(wrong == 0 ? "all good" : "\(wrong) wrong"); exit(wrong == 0 ? 0 : 1)
