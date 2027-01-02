import SwiftUI
import UserNotifications
import WatchKit

final class Delegate: NSObject, WKApplicationDelegate {
  func applicationDidFinishLaunching() { if let s = Sample.name { Sample.show(s, Model.shared) } else { Phone.one.begin() } }
  func handle(_ tasks: Set<WKRefreshBackgroundTask>) {
    for t in tasks { if let w = t as? WKWatchConnectivityRefreshBackgroundTask { Phone.one.wait(for: w) } else { t.setTaskCompletedWithSnapshot(false) } }
  }
}

@main struct WatchApp: App {
  @WKApplicationDelegateAdaptor(Delegate.self) private var delegate
  @StateObject private var m = Model.shared
  @Environment(\.scenePhase) private var phase
  var body: some Scene {
    WindowGroup {
      Root(m: m)
        .onOpenURL { u in if let id = URLComponents(url: u, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "id" })?.value, !id.isEmpty { m.page = 1; m.path = [id] } }
        // While somebody looks, it asks again and again; else it costs nothing.
        .task(id: phase) { while phase == .active, Sample.name == nil, !Task.isCancelled { await m.ask(Ask("look")); try? await Task.sleep(nanoseconds: 8_000_000_000) } }
    }
    WKNotificationScene(controller: BellController.self, category: "bell")
  }
}

struct Root: View {
  @ObservedObject var m: Model
  @State private var devices = false
  @State private var turned = 0.0
  @State private var step = 0
  var body: some View {
    if !m.state.ready { FirstPage() } else {
      NavigationStack(path: $m.path) {
        TabView(selection: $m.page) {
          RemotePage(m: m).focusable(m.state.now != nil).digitalCrownRotation($turned, from: -100_000, through: 100_000, by: 1, sensitivity: .low, isContinuous: false, isHapticFeedbackEnabled: true)
            .digitalCrownAccessory(.hidden)
            .onChange(of: turned) { _, v in let n = Int(v.rounded()); if n != step { m.crown(n > step); step = n } }
            .toolbar { ToolbarItem(placement: .topBarLeading) { Button { devices = true } label: { Ic(Ic.of(m.state.chosen?.kind ?? "tv")).frame(width: 19, height: 19) }.accessibilityLabel("Choose a device") } }
            .tag(0)
          OnNowPage(m: m).tag(1)
        }.tabViewStyle(.verticalPage).background(.black)
          .navigationDestination(for: String.self) { ChannelPage(m: m, id: $0) }
      }.sheet(isPresented: $devices) { DevicesPage(m: m) }
        .onAppear { devices = Sample.name == "devices" }
    }
  }
}

struct OnNowPage: View {
  @ObservedObject var m: Model
  var body: some View {
    GeometryReader { g in
      let s = Scale(WKInterfaceDevice.current().screenBounds.size)
      TimelineView(.periodic(from: .now, by: 30)) { t in
        if m.state.on.isEmpty { NoFavourites(s: s).frame(height: g.size.height) } else {
          ScrollView { OnNowRows(m: m, s: s, t: m.time(t.date)) { c, row in NavigationLink(value: c.id) { row }.buttonStyle(Pressed()) } }
        }
      }
    }.navigationTitle("On now")
  }
}

struct DevicesPage: View {
  @ObservedObject var m: Model
  @Environment(\.dismiss) private var close
  var body: some View { ScrollView { DeviceRows(m: m, s: Scale(WKInterfaceDevice.current().screenBounds.size)) { close() } }.background(.black) }
}

/// The reminder that the phone sets, a moment after the wrist came up.
final class BellController: WKUserNotificationHostingController<BellScene> {
  private var bell: WristState.Bell?
  override class var isInteractive: Bool { true }
  override class var sashColor: Color? { Hue.tile }
  override func didReceive(_ notification: UNNotification) { bell = (notification.request.content.userInfo["payload"] as? String).flatMap(WristState.Bell.init(payload:)) }
  override var body: BellScene { BellScene(b: bell) { [weak self] in self?.performDismissAction() } }
}

struct BellScene: View {
  let b: WristState.Bell?
  let close: () -> Void
  @State private var words = "Watch on TV"
  var body: some View {
    if let b {
      BellLook(b: b, s: Scale(WKInterfaceDevice.current().screenBounds.size), button: words) {
        words = "One moment"
        Task {
          let m = Model.shared
          // From here it always goes to the TV, whatever was controlled last.
          if m.state.chosen?.kind == "phone", let tv = m.state.devices.first(where: { $0.kind == "tv" }) { await m.ask(Ask("device", tv.id)) }
          let ok = await m.watch(b.channel)
          tapped(ok)
          if ok { close() } else { words = m.said.isEmpty ? "Try again" : m.said }
        }
      }
    }
  }
}
