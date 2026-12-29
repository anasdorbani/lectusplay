// swift-tools-version: 5.9
// The shared Rust core as a ready framework. apps/apple.sh makes Frameworks/lectusplay_bridge.xcframework; the app opens it at the start (flutter_rust_bridge).
import PackageDescription

let package = Package(
    name: "lectusplay_bridge",
    platforms: [.iOS("15.0"), .macOS("12.0")],
    products: [.library(name: "lectusplay-bridge", targets: ["lectusplay_bridge_package", "lectusplay_bridge"])],
    dependencies: [.package(name: "FlutterFramework", path: "../FlutterFramework")],
    targets: [
        .binaryTarget(name: "lectusplay_bridge", path: "Frameworks/lectusplay_bridge.xcframework"),
        .target(name: "lectusplay_bridge_package", dependencies: ["lectusplay_bridge", .product(name: "FlutterFramework", package: "FlutterFramework")], path: "Sources/lectusplay_bridge"),
    ]
)
