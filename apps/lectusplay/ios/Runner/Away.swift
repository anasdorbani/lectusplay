import AVFoundation
import AVKit

#if os(iOS)
  import Flutter
  import UIKit
  typealias Plain = UIView
#else
  import AppKit
  import FlutterMacOS
  typealias Plain = NSView
#endif

/// The player of Apple, for what only it can do: AirPlay, and on an iPhone the small window over other apps (lib/engines/apple.dart). The Mac app uses this file too.
final class Away: NSObject {
  static let one = Away()
  private var line: FlutterMethodChannel?
  private var player: AVPlayer?
  private let screen = Screen()
  private var watch: Any?
  private var seen: [NSKeyValueObservation] = []
  private var ends: [NSObjectProtocol] = []
  private var wanted = false, begun = false, live = false
  private var pace: Float = 1
  private var from = 0.0
  private var sounds: AVMediaSelectionGroup?, words: AVMediaSelectionGroup?
  private var picker: AVRoutePickerView?

  func register(_ messenger: FlutterBinaryMessenger, _ registrar: FlutterPluginRegistrar) {
    let l = FlutterMethodChannel(name: "lectusplay/apple", binaryMessenger: messenger)
    line = l
    registrar.register(Screens(screen), withId: "lectusplay/apple-picture")
    l.setMethodCallHandler { [weak self] call, result in
      guard let self else { return result(nil) }
      let m = call.arguments as? [String: Any] ?? [:]
      switch call.method {
      case "can":
        #if os(iOS)
          return result(["air": true, "float": AVPictureInPictureController.isPictureInPictureSupported()])
        #else
          return result(["air": true, "float": false])
        #endif
      case "open": self.open(m)
      case "stop": self.stop()
      case "run":
        self.wanted = m["on"] as? Bool ?? false
        if self.wanted { self.player?.playImmediately(atRate: self.pace) } else { self.player?.pause() }
      case "seek": self.seek((m["to"] as? Double ?? 0))
      case "volume": self.player?.volume = Float(m["v"] as? Double ?? 1)
      case "speed":
        self.pace = Float(m["v"] as? Double ?? 1)
        if self.wanted { self.player?.rate = self.pace }
      case "sound": self.choose(self.sounds, m["key"] as? String)
      case "words": self.choose(self.words, m["key"] as? String)
      case "pick": self.pick()
      case "float": self.float(m["on"] as? Bool ?? true)
      default: return result(FlutterMethodNotImplemented)
      }
      result(nil)
    }
  }

  private func tell(_ what: String, _ m: [String: Any] = [:]) { line?.invokeMethod(what, arguments: m) }

  // ---- what plays

  private func open(_ m: [String: Any]) {
    clear()
    let text = m["url"] as? String ?? ""
    guard let url = text.contains("://") ? URL(string: text) : URL(fileURLWithPath: text) else { return tell("lost", ["code": 0, "strange": true]) }
    #if os(iOS)
      try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback, policy: .longFormVideo)
      try? AVAudioSession.sharedInstance().setActive(true)
    #endif
    wanted = m["on"] as? Bool ?? true
    live = m["live"] as? Bool ?? false
    pace = Float(m["speed"] as? Double ?? 1)
    from = m["from"] as? Double ?? 0
    let heads = m["headers"] as? [String: String] ?? [:]
    let asset = AVURLAsset(url: url, options: heads.isEmpty ? nil : ["AVURLAssetHTTPHeaderFieldsKey": heads])
    let item = AVPlayerItem(asset: asset)
    let p = player ?? AVPlayer()
    player = p
    p.allowsExternalPlayback = true
    #if os(iOS)
      p.usesExternalPlaybackWhileExternalScreenIsActive = true
      p.preventsDisplaySleepDuringVideoPlayback = true
    #endif
    p.volume = Float(m["volume"] as? Double ?? 1)
    p.replaceCurrentItem(with: item)
    screen.show(p)
    seen = [
      item.observe(\.status) { [weak self] i, _ in DispatchQueue.main.async { self?.stands(i) } },
      p.observe(\.timeControlStatus) { [weak self] p, _ in DispatchQueue.main.async { self?.moves(p) } },
      p.observe(\.isExternalPlaybackActive) { [weak self] p, _ in DispatchQueue.main.async { self?.where_(p) } },
      item.observe(\.presentationSize) { [weak self] i, _ in DispatchQueue.main.async { self?.facts(i) } },
    ]
    let news = NotificationCenter.default
    ends = [
      news.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main) { [weak self] _ in self?.tell("ended") },
      news.addObserver(forName: .AVPlayerItemFailedToPlayToEndTime, object: item, queue: .main) { [weak self] n in self?.broken(item, n.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? NSError) },
    ]
    watch = p.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 4), queue: .main) { [weak self] _ in self?.tick() }
    Task { @MainActor [weak self] in
      let s = try? await asset.loadMediaSelectionGroup(for: .audible), w = try? await asset.loadMediaSelectionGroup(for: .legible)
      guard let self, self.player?.currentItem === item else { return }
      self.sounds = s ?? nil
      self.words = w ?? nil
      // Lines stand there only when somebody asked for them.
      if let w = self.words { item.select(nil, in: w) }
      self.tracks()
    }
    where_(p)
  }

  private func stands(_ i: AVPlayerItem) {
    guard i === player?.currentItem else { return }
    if i.status == .failed { return broken(i, i.error as NSError?) }
    guard i.status == .readyToPlay, !begun else { return }
    begun = true
    facts(i)
    if from > 0, !live { seek(from) }
    tell("picture")
    #if os(iOS)
      ready()
    #endif
    if wanted { player?.playImmediately(atRate: pace) }
  }

  private func broken(_ i: AVPlayerItem, _ e: NSError?) {
    guard i === player?.currentItem else { return }
    let code = i.errorLog()?.events.last?.errorStatusCode ?? 0
    let strange: Set<Int> = [-11821, -11828, -11829, -11833, -11838, -11848, -12642, -12927]
    tell("lost", ["code": (400..<600).contains(code) ? code : 0, "strange": strange.contains(e?.code ?? 0) || strange.contains((e?.userInfo[NSUnderlyingErrorKey] as? NSError)?.code ?? 0)])
  }

  private func moves(_ p: AVPlayer) {
    guard p === player, begun else { return }
    tell("waits", ["on": p.timeControlStatus == .waitingToPlayAtSpecifiedRate])
    // Somebody pressed pause on the other screen, in the small window or on the headphones.
    let on = p.timeControlStatus != .paused
    if on != wanted, let i = p.currentItem, i.duration.isIndefinite || i.currentTime() < i.duration { wanted = on; tell("on", ["on": on]) }
  }

  private func tick() {
    guard let i = player?.currentItem, begun else { return }
    let at = i.currentTime().seconds, whole = i.duration.isNumeric ? i.duration.seconds : 0
    guard at.isFinite else { return }
    let ahead = i.loadedTimeRanges.map(\.timeRangeValue).first { $0.start.seconds <= at + 1 && $0.end.seconds > at }.map { $0.end.seconds - at } ?? 0
    let back = live ? max(0, at - (i.seekableTimeRanges.first?.timeRangeValue.start.seconds ?? at)) : 0
    tell("tick", ["position": at, "length": whole, "ahead": ahead, "back": back, "bits": i.accessLog()?.events.last?.observedBitrate ?? 0])
  }

  private func facts(_ i: AVPlayerItem) {
    let s = i.presentationSize
    var m: [String: Any] = ["width": Double(s.width), "height": Double(s.height), "frames": 0.0, "picture": "", "sound": ""]
    func name(_ t: AVAssetTrack?) -> String {
      guard let f = t?.formatDescriptions.first else { return "" }
      let c = CMFormatDescriptionGetMediaSubType(f as! CMFormatDescription)
      return String(bytes: [24, 16, 8, 0].map { UInt8((c >> $0) & 255) }, encoding: .ascii)?.trimmingCharacters(in: .whitespaces) ?? ""
    }
    for t in i.tracks.compactMap(\.assetTrack) {
      if t.mediaType == .video { m["picture"] = name(t); m["frames"] = Double(t.nominalFrameRate) }
      if t.mediaType == .audio { m["sound"] = name(t) }
    }
    tell("facts", m)
  }

  private func seek(_ to: Double) {
    guard let p = player, let i = p.currentItem else { return }
    let least = live ? i.seekableTimeRanges.first?.timeRangeValue.start.seconds ?? 0 : 0
    let end = i.seekableTimeRanges.last?.timeRangeValue.end.seconds ?? to
    p.seek(to: CMTime(seconds: min(max(to, least), max(least, live ? end - 3 : end)), preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: CMTime(value: 1, timescale: 2))
  }

  private func tracks() {
    func list(_ g: AVMediaSelectionGroup?) -> [[String: Any]] {
      guard let g, let i = player?.currentItem else { return [] }
      let now = i.currentMediaSelection.selectedMediaOption(in: g)
      return g.options.enumerated().filter { !$1.hasMediaCharacteristic(.containsOnlyForcedSubtitles) }.map { ["key": "\($0)", "language": $1.extendedLanguageTag ?? "", "title": $1.displayName, "on": $1 == now] }
    }
    tell("tracks", ["sounds": list(sounds), "words": list(words)])
  }

  private func choose(_ g: AVMediaSelectionGroup?, _ key: String?) {
    guard let g, let i = player?.currentItem else { return }
    let n = Int(key ?? "") ?? -1
    i.select(g.options.indices.contains(n) ? g.options[n] : nil, in: g)
    tracks()
  }

  private func clear() {
    #if os(iOS)
      asks?.invalidate()
      asks = nil
    #endif
    if let w = watch { player?.removeTimeObserver(w) }
    watch = nil
    seen = []
    ends.forEach(NotificationCenter.default.removeObserver)
    ends = []
    begun = false
    sounds = nil
    words = nil
  }

  private func stop() {
    clear()
    wanted = false
    player?.pause()
    player?.replaceCurrentItem(with: nil)
  }

  // ---- AirPlay

  /// The list of Apple TVs and speakers, as if its button had been pressed: the app has one of its own.
  private func pick() {
    picker?.removeFromSuperview()
    let v = AVRoutePickerView(frame: CGRect(x: 0, y: 0, width: 44, height: 44))
    v.delegate = self
    picker = v
    #if os(iOS)
      v.prioritizesVideoDevices = true
      v.alpha = 0.02
      v.isAccessibilityElement = false
      guard let w = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return tell("picked") }
      v.center = CGPoint(x: w.bounds.midX, y: w.bounds.maxY - 80)
      w.addSubview(v)
      guard let b = v.subviews.compactMap({ $0 as? UIButton }).first else { return tell("picked") }
      b.sendActions(for: .touchUpInside)
    #else
      v.player = player
      v.alphaValue = 0.02
      guard let c = NSApp.keyWindow?.contentView ?? NSApp.windows.first?.contentView else { return tell("picked") }
      v.setFrameOrigin(NSPoint(x: c.bounds.midX - 22, y: c.isFlipped ? c.bounds.maxY - 140 : 96))
      c.addSubview(v)
      guard let b = v.subviews.compactMap({ $0 as? NSButton }).first else { return tell("picked") }
      b.performClick(nil)
    #endif
  }

  private func where_(_ p: AVPlayer) {
    guard p === player else { return }
    var name = ""
    if p.isExternalPlaybackActive {
      name = "AirPlay"
      #if os(iOS)
        if let o = AVAudioSession.sharedInstance().currentRoute.outputs.first(where: { $0.portType == .airPlay }) { name = o.portName }
      #endif
    }
    tell("away", ["name": name])
  }

  // ---- the small window of an iPhone

  #if os(iOS)
    private var small: AVPictureInPictureController?
    private var asks: Timer?
    /// Made as soon as something plays: iOS needs a moment before the window can open.
    private func ready() {
      guard small == nil else { return }
      small = AVPictureInPictureController(playerLayer: screen.film)
      small?.delegate = self
      small?.canStartPictureInPictureAutomaticallyFromInline = true
    }
    private func float(_ on: Bool) {
      asks?.invalidate()
      asks = nil
      if !on { small?.stopPictureInPicture(); return }
      ready()
      guard small != nil else { return tell("float", ["on": false, "failed": true]) }
      // iOS says "possible" a little before it is, and then drops the wish without a word. So it is asked again until the window opens.
      var left = 32
      let t = Timer(timeInterval: 0.25, repeats: true) { [weak self] t in
        guard let self, let s = self.small, !s.isPictureInPictureActive else { return t.invalidate() }
        left -= 1
        if left < 0 {
          t.invalidate()
          self.asks = nil
          return self.tell("float", ["on": false, "failed": true])
        }
        if s.isPictureInPicturePossible { s.startPictureInPicture() }
      }
      asks = t
      RunLoop.main.add(t, forMode: .common)
      t.fire()
    }
    private func opened() { asks?.invalidate(); asks = nil; tell("float", ["on": true]) }
  #else
    private func float(_ on: Bool) {}
  #endif
}

extension Away: AVRoutePickerViewDelegate {
  func routePickerViewDidEndPresentingRoutes(_ v: AVRoutePickerView) {
    // The way there takes a moment after the list has closed.
    DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { [weak self] in self?.tell("picked") }
    v.removeFromSuperview()
  }
}

#if os(iOS)
  extension Away: AVPictureInPictureControllerDelegate {
    // Already now, so that leaving the app at the same moment does not pause it.
    func pictureInPictureControllerWillStartPictureInPicture(_ c: AVPictureInPictureController) { opened() }
    func pictureInPictureControllerDidStopPictureInPicture(_ c: AVPictureInPictureController) { tell("float", ["on": false]) }
    func pictureInPictureController(_ c: AVPictureInPictureController, failedToStartPictureInPictureWithError e: Error) { asks?.invalidate(); asks = nil; tell("float", ["on": false, "failed": true]) }
    func pictureInPictureController(_ c: AVPictureInPictureController, restoreUserInterfaceForPictureInPictureStopWithCompletionHandler done: @escaping (Bool) -> Void) { done(true) }
  }
#endif

/// The picture itself. There is one, which moves to the page that shows it last.
final class Screen: Plain {
  #if os(iOS)
    override class var layerClass: AnyClass { AVPlayerLayer.self }
    var film: AVPlayerLayer { layer as! AVPlayerLayer }
  #else
    let film = AVPlayerLayer()
    override init(frame: NSRect) { super.init(frame: frame); layer = film; wantsLayer = true }
    required init?(coder: NSCoder) { nil }
  #endif
  func show(_ p: AVPlayer) {
    if film.player !== p { film.player = p }
    film.videoGravity = .resizeAspect
  }
}

/// Holds [Screen] as large as it is itself.
final class Frame: Plain {
  let screen: Screen
  init(_ s: Screen) {
    screen = s
    super.init(frame: .zero)
    take()
  }
  required init?(coder: NSCoder) { nil }
  func take() { screen.frame = bounds; addSubview(screen) }
  #if os(iOS)
    override func layoutSubviews() { super.layoutSubviews(); if screen.superview === self { screen.frame = bounds } }
  #else
    override func layout() { super.layout(); if screen.superview === self { screen.frame = bounds } }
  #endif
}

final class Screens: NSObject, FlutterPlatformViewFactory {
  let screen: Screen
  init(_ s: Screen) { screen = s }
  #if os(iOS)
    final class Held: NSObject, FlutterPlatformView {
      let frame: Frame
      init(_ s: Screen) { frame = Frame(s) }
      func view() -> UIView { frame }
    }
    func create(withFrame frame: CGRect, viewIdentifier id: Int64, arguments: Any?) -> FlutterPlatformView { Held(screen) }
  #else
    func create(withViewIdentifier id: Int64, arguments: Any?) -> NSView { Frame(screen) }
  #endif
}
