import AppIntents

/// The round button in the Smart Stack. The widget cannot talk to the phone, so the app opens and does it.
struct StartChannel: AppIntent {
  static let title: LocalizedStringResource = "Watch on TV"
  static let openAppWhenRun = true
  static let isDiscoverable = false
  @Parameter(title: "Channel") var channel: String
  init() {}
  init(_ channel: String) { self.channel = channel }

  /// Plugged in by the app; in the widget there is nothing.
  @MainActor static var run: ((String) async -> Void)?
  @MainActor func perform() async throws -> some IntentResult { await Self.run?(channel); return .result() }
}
