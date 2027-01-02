import Flutter
import UIKit
import UserNotifications

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    UNUserNotificationCenter.current().delegate = self // lib/notices_system.dart
    Hand.one.begin() // before anything else: the watch may have started the app
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  /// Films came while the app slept (Loads.swift).
  override func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String, completionHandler: @escaping () -> Void) {
    Loads.one.woken(identifier, completionHandler)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    Loads.one.register(engineBridge.applicationRegistrar.messenger())
    Playing.register(engineBridge.applicationRegistrar.messenger())
    Places.one.register(engineBridge.applicationRegistrar.messenger())
    Hand.one.register(engineBridge.applicationRegistrar.messenger())
    if let r = engineBridge.pluginRegistry.registrar(forPlugin: "Away") { Away.one.register(engineBridge.applicationRegistrar.messenger(), r) }
    // lib/outside.dart: a page such as a trailer, in the browser or its own app
    FlutterMethodChannel(name: "lectusplay/install", binaryMessenger: engineBridge.applicationRegistrar.messenger()).setMethodCallHandler { call, result in
      guard call.method == "web", let url = URL(string: call.arguments as? String ?? "") else { return result(FlutterMethodNotImplemented) }
      UIApplication.shared.open(url) { result($0) }
    }
  }
}
