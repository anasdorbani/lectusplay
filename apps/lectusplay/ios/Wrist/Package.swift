// swift-tools-version:5.9
// What the watch and the phone both know: reading the state, the times, and how to ask the TV. Plain Swift, tested on a Mac without a watch: swift test
// In Runner.xcodeproj the same files are part of the targets Runner, Watch and WatchWidget.
import PackageDescription

let package = Package(
  name: "Wrist",
  platforms: [.macOS(.v13), .iOS(.v15), .watchOS(.v10)],
  targets: [.target(name: "Wrist"), .testTarget(name: "WristTests", dependencies: ["Wrist"])]
)
