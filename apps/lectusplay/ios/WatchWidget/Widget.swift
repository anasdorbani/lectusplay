import AppIntents
import SwiftUI
import WidgetKit

struct Moment: TimelineEntry {
  let date: Date
  let bell: WristState.Bell?
  /// The Smart Stack brings it up in the half hour before, the nearer the higher.
  var relevance: TimelineEntryRelevance? {
    guard let b = bell else { return TimelineEntryRelevance(score: 0) }
    let left = b.from.timeIntervalSince(date)
    return left > 1800 ? TimelineEntryRelevance(score: 0) : TimelineEntryRelevance(score: left > WristState.Bell.ahead ? 50 : 100, duration: max(60, left + WristState.Bell.after))
  }
}

struct Times: TimelineProvider {
  static let example = WristState.Bell(id: "", title: "Lakeside v Eastferry", one: "LA", two: "EA", oneColor: "", twoColor: "", channel: "", on: "Pitch One", from: Calendar.current.date(bySettingHour: 21, minute: 15, second: 0, of: Date()) ?? Date())
  func placeholder(in context: Context) -> Moment { Moment(date: example, bell: Self.example) }
  private var example: Date { Self.example.from.addingTimeInterval(-7200) }
  func getSnapshot(in context: Context, completion: @escaping (Moment) -> Void) {
    let b = Kept.state().bell(Date())
    completion(context.isPreview && b == nil ? Moment(date: example, bell: Self.example) : Moment(date: Date(), bell: b))
  }
  func getTimeline(in context: Context, completion: @escaping (Timeline<Moment>) -> Void) {
    let s = Kept.state()
    completion(Timeline(entries: s.moments(from: Date()).map { Moment(date: $0, bell: s.bell($0)) }, policy: .atEnd))
  }
}

struct Face: View {
  let e: Moment
  @Environment(\.widgetFamily) private var family
  @Environment(\.showsWidgetContainerBackground) private var stack
  var body: some View {
    Group {
      switch family {
      case .accessoryCircular: ZStack { AccessoryWidgetBackground(); RoundFace(b: e.bell, t: e.date) }.widgetAccentable()
      case .accessoryCorner: Ic("bell").padding(8).widgetAccentable().widgetLabel(e.bell.map { "\($0.words(e.date)) \($0.title)" } ?? "No reminders")
      case .accessoryInline: Text(e.bell.map { "\($0.words(e.date)) \($0.title)" } ?? "No reminders")
      default:
        if stack, let b = e.bell { StackFace(b: b, t: e.date) { Button(intent: StartChannel(b.channel)) { StartSign() }.buttonStyle(.plain).accessibilityLabel("Watch on TV") } } else { WideFace(b: e.bell, t: e.date) }
      }
    }.containerBackground(Hue.deep, for: .widget).widgetURL(e.bell.flatMap { URL(string: "lectusplay://channel?id=\($0.channel.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? "")") })
  }
}

@main struct BellWidget: Widget {
  var body: some WidgetConfiguration {
    StaticConfiguration(kind: "bell", provider: Times()) { Face(e: $0) }
      .configurationDisplayName("Next reminder").description("The next match or programme you asked to be told about.")
      .supportedFamilies([.accessoryRectangular, .accessoryCircular, .accessoryCorner, .accessoryInline])
  }
}
