import AVFoundation
import Flutter
import MediaPlayer
import UIKit

/// What plays, on the lock screen and in the Control Center, and the buttons there (lib/engines/keys.dart). The sound itself comes from mpv.
enum Playing {
  private static var line: FlutterMethodChannel?
  private static var picture = ""  // the address of the one that is shown

  static func register(_ messenger: FlutterBinaryMessenger) {
    let l = FlutterMethodChannel(name: "lectusplay/playing", binaryMessenger: messenger)
    line = l
    l.setMethodCallHandler { call, result in
      let m = call.arguments as? [String: Any] ?? [:]
      switch call.method {
      case "shows": shows(m)
      case "runs": runs(m)
      case "gone": gone()
      default: return result(FlutterMethodNotImplemented)
      }
      result(nil)
    }
    let keys = MPRemoteCommandCenter.shared()
    func on(_ c: MPRemoteCommand, _ name: String, _ value: Any? = nil) {
      c.addTarget { _ in line?.invokeMethod(name, arguments: value); return .success }
    }
    on(keys.playCommand, "run", true)
    on(keys.pauseCommand, "run", false)
    on(keys.togglePlayPauseCommand, "run")
    on(keys.nextTrackCommand, "next")
    on(keys.previousTrackCommand, "previous")
    keys.changePlaybackPositionCommand.addTarget { e in
      guard let to = (e as? MPChangePlaybackPositionCommandEvent)?.positionTime else { return .commandFailed }
      line?.invokeMethod("seek", arguments: to)
      return .success
    }
    // A call, or a headset that was pulled out: it rests, and goes on after the call when iOS says so.
    let news = NotificationCenter.default
    news.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { n in
      guard MPNowPlayingInfoCenter.default().nowPlayingInfo != nil, let raw = n.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt, let kind = AVAudioSession.InterruptionType(rawValue: raw) else { return }
      if kind == .began { return line?.invokeMethod("run", arguments: false) ?? () }
      let more = AVAudioSession.InterruptionOptions(rawValue: n.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0)
      if more.contains(.shouldResume) { line?.invokeMethod("run", arguments: true) }
    }
    news.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { n in
      guard MPNowPlayingInfoCenter.default().nowPlayingInfo != nil, n.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue else { return }
      line?.invokeMethod("run", arguments: false)
    }
  }

  private static func shows(_ m: [String: Any]) {
    // Without this iOS is silent as soon as the screen goes off or the switch at the side says so.
    let sound = AVAudioSession.sharedInstance(), mode: AVAudioSession.Mode = m["film"] as? Bool == true ? .moviePlayback : .default
    // For AirPlay Away.swift may have asked for more already.
    if sound.category != .playback || sound.mode != mode { try? sound.setCategory(.playback, mode: mode) }
    try? sound.setActive(true)
    let live = m["live"] as? Bool ?? false, film = m["film"] as? Bool ?? false
    var info: [String: Any] = [
      MPMediaItemPropertyTitle: m["title"] as? String ?? "", MPMediaItemPropertyArtist: m["artist"] as? String ?? "", MPMediaItemPropertyAlbumTitle: m["album"] as? String ?? "",
      MPNowPlayingInfoPropertyElapsedPlaybackTime: 0.0, MPNowPlayingInfoPropertyPlaybackRate: 1.0, MPNowPlayingInfoPropertyIsLiveStream: live,
      MPNowPlayingInfoPropertyMediaType: (film ? MPNowPlayingInfoMediaType.video : .audio).rawValue,
    ]
    if let length = m["length"] as? Double, length > 0, !live { info[MPMediaItemPropertyPlaybackDuration] = length }
    MPRemoteCommandCenter.shared().changePlaybackPositionCommand.isEnabled = !live
    let at = m["picture"] as? String ?? ""
    if at == picture, let had = MPNowPlayingInfoCenter.default().nowPlayingInfo?[MPMediaItemPropertyArtwork] { info[MPMediaItemPropertyArtwork] = had }
    MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    if at == picture { return }
    picture = at
    guard let url = URL(string: at) else { return }
    URLSession.shared.dataTask(with: url) { data, _, _ in
      guard let data, let i = UIImage(data: data) else { return }
      DispatchQueue.main.async {
        guard picture == at, var now = MPNowPlayingInfoCenter.default().nowPlayingInfo else { return }
        now[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: i.size) { _ in i }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = now
      }
    }.resume()
  }

  private static func runs(_ m: [String: Any]) {
    guard var info = MPNowPlayingInfoCenter.default().nowPlayingInfo else { return }
    let on = m["on"] as? Bool ?? false
    info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = m["at"] as? Double ?? 0
    info[MPNowPlayingInfoPropertyPlaybackRate] = on ? m["pace"] as? Double ?? 1 : 0
    MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    if on { try? AVAudioSession.sharedInstance().setActive(true) }
  }

  private static func gone() {
    picture = ""
    MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
  }
}
