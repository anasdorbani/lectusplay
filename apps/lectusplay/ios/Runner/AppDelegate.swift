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
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    // lib/outside.dart: a page such as a trailer, in the browser or its own app
    FlutterMethodChannel(name: "lectusplay/install", binaryMessenger: engineBridge.applicationRegistrar.messenger()).setMethodCallHandler { call, result in
      guard call.method == "web", let url = URL(string: call.arguments as? String ?? "") else { return result(FlutterMethodNotImplemented) }
      UIApplication.shared.open(url) { result($0) }
    }
  }
}
