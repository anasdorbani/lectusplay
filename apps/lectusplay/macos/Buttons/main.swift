// Tries Runner/Playing.swift on a Mac without the app: apps/pack/buttons.sh. It plays silence, says that it plays a film, and then real media keys are pressed, as a keyboard does.
import AVFoundation
import Cocoa
import MediaPlayer

/// Stands in for Flutter: it keeps what the native side would tell the app.
final class Line: FlutterBinaryMessenger {}
var heard: [(String, Any?)] = []
var app: ((FlutterMethodCall, @escaping FlutterResult) -> Void)?

func turn(_ seconds: Double, until ok: () -> Bool = { false }) {
  let end = Date().addingTimeInterval(seconds)
  while Date() < end, !ok() { if let e = NSApp.nextEvent(matching: .any, until: Date().addingTimeInterval(0.05), inMode: .default, dequeue: true) { NSApp.sendEvent(e) } }
}
func key(_ k: Int32) {
  for down in [true, false] {
    let flags = NSEvent.ModifierFlags(rawValue: down ? 0xA00 : 0xB00)
    NSEvent.otherEvent(with: .systemDefined, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, subtype: 8, data1: Int((k << 16) | ((down ? 0xA : 0xB) << 8)), data2: -1)?.cgEvent?.post(tap: .cghidEventTap)
  }
}
var bad = 0
func see(_ what: String, _ ok: Bool) { print(ok ? "ok  " : "BAD ", what); if !ok { bad += 1 } }

NSApplication.shared.setActivationPolicy(.regular)
NSApp.finishLaunching()
Playing.register(Line())
func tell(_ what: String, _ m: [String: Any] = [:]) { app?(FlutterMethodCall(methodName: what, arguments: m)) { _ in } }

// macOS gives the keys to who really makes sound.
let engine = AVAudioEngine(), player = AVAudioPlayerNode(), shape = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 2)!
engine.attach(player); engine.connect(player, to: engine.mainMixerNode, format: shape)
let quiet = AVAudioPCMBuffer(pcmFormat: shape, frameCapacity: 44100)!; quiet.frameLength = 44100
for c in 0..<2 { for i in 0..<44100 { quiet.floatChannelData![c][i] = Float(sin(Double(i) / 20) * 0.001) } }
let sounds = (try? engine.start()) != nil
if sounds { player.scheduleBuffer(quiet, at: nil, options: .loops); player.play() }
print("    sound:", sounds)

tell("shows", ["title": "Metropolis", "artist": "", "album": "", "picture": "", "length": 5400.0, "live": false, "film": true]); tell("runs", ["on": true, "at": 60.0, "pace": 1.0]); turn(2)
let info = MPNowPlayingInfoCenter.default()
see("a film is shown with its length", info.nowPlayingInfo?[MPMediaItemPropertyTitle] as? String == "Metropolis" && info.nowPlayingInfo?[MPMediaItemPropertyPlaybackDuration] as? Double == 5400)
see("as playing, at its place", info.playbackState == .playing && info.nowPlayingInfo?[MPNowPlayingInfoPropertyElapsedPlaybackTime] as? Double == 60)
see("and the line can be moved", MPRemoteCommandCenter.shared().changePlaybackPositionCommand.isEnabled)

for (name, k, what) in [("play and pause", NX_KEYTYPE_PLAY, "run"), ("next", NX_KEYTYPE_NEXT, "next"), ("back", NX_KEYTYPE_PREVIOUS, "previous")] {
  heard = []; key(Int32(k)); turn(5) { !heard.isEmpty }
  see("the key for \(name) arrives: \(heard.map { "\($0.0) \($0.1 ?? "")" })", heard.first?.0 == what)
  turn(0.5)
}

tell("shows", ["title": "Northline", "artist": "", "album": "", "picture": "", "length": 0.0, "live": true, "film": true]); tell("runs", ["on": false, "at": 0.0, "pace": 1.0]); turn(0.5)
see("a channel has no length and no line", info.nowPlayingInfo?[MPMediaItemPropertyPlaybackDuration] == nil && info.nowPlayingInfo?[MPNowPlayingInfoPropertyIsLiveStream] as? Bool == true && !MPRemoteCommandCenter.shared().changePlaybackPositionCommand.isEnabled)
see("paused is told", info.playbackState == .paused)
tell("gone"); turn(0.3)
see("afterwards nothing is shown", info.nowPlayingInfo == nil)
exit(bad == 0 ? 0 : 1)
