import Cocoa

// How the window opens and what it remembers, without the app: apps/pack/window.sh
setvbuf(stdout, nil, _IONBF, 0)
var wrong = 0
func check(_ what: String, _ ok: Bool, _ w: NSWindow) { print(ok ? "ok   " : "WRONG", what, NSStringFromRect(w.frame)); if !ok { wrong += 1 } }
func wait(_ s: Double, until done: () -> Bool = { false }) { let end = Date().addingTimeInterval(s); while Date() < end, !done() {
  if let e = NSApplication.shared.nextEvent(matching: .any, until: Date().addingTimeInterval(0.05), inMode: .default, dequeue: true) { NSApplication.shared.sendEvent(e) }
} }
let whole = CommandLine.arguments.count > 1           // also the whole screen: that takes over the computer for a moment
let app = NSApplication.shared
app.setActivationPolicy(whole ? .regular : .prohibited)
app.finishLaunching()
let name = "lectusplay.window.test", kept = UserDefaults(suiteName: name)!
let start = CommandLine.arguments.last!                       // the app is started three times: "whole", "second" and "third"
if start != "second" && start != "third" { kept.removePersistentDomain(forName: name) }
var places: [Place] = []
func open() -> NSWindow {
  let w = NSWindow(contentRect: NSRect(x: 335, y: 390, width: 800, height: 600), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: true)
  w.isReleasedWhenClosed = false
  w.contentView = NSView(frame: .zero)
  w.contentMinSize = NSSize(width: 700, height: 500)          // the screen of a computer of GitHub is small
  places.append(Place(w, kept: kept))
  return w
}
let there = NSRect(x: NSScreen.main!.visibleFrame.minX + 30, y: NSScreen.main!.visibleFrame.minY + 40, width: 760, height: 600)
let room = NSScreen.main!.visibleFrame
func middle(_ w: NSWindow) -> Bool { abs(w.frame.midX - room.midX) < 2 && w.frame.minX > room.minX && w.frame.width > 700 }

func show(_ w: NSWindow) { app.activate(ignoringOtherApps: true); w.makeKeyAndOrderFront(nil) }
switch start {
case "second":
  let w = open(); show(w); wait(12) { w.styleMask.contains(.fullScreen) }; wait(3)
  check("it opens on the whole screen", w.styleMask.contains(.fullScreen), w)
  w.toggleFullScreen(nil); wait(10) { !kept.bool(forKey: "window whole") }; wait(2)
  check("out of it, back to its place", !w.styleMask.contains(.fullScreen) && w.frame == there, w)
case "third":
  let w = open(); show(w); wait(4)
  check("and then it opens there", w.frame == there && !w.styleMask.contains(.fullScreen), w)
  kept.removePersistentDomain(forName: name)
default:
  var w = open()
  check("the first time in the middle", middle(w), w)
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
    w = open(); show(w); wait(2)
    check("no whole screen by itself", !w.styleMask.contains(.fullScreen), w)
    w.toggleFullScreen(nil); wait(10) { kept.bool(forKey: "window whole") }; wait(2)
    check("the whole screen is remembered", kept.bool(forKey: "window whole") && kept.string(forKey: "window") == NSStringFromRect(there), w)
  } else { kept.removePersistentDomain(forName: name) }
}
kept.synchronize()
print(wrong == 0 ? "all good" : "\(wrong) wrong"); exit(wrong == 0 ? 0 : 1)
