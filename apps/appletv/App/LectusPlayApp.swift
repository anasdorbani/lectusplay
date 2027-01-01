import AVFoundation
import SwiftUI

@main struct LectusPlayApp: App {
    @State private var store = Store(Kept())

    init() { try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback) }
    var body: some Scene {
        WindowGroup {
            RootView().environment(store).preferredColorScheme(.dark).task { await store.start() }
        }
    }
}
