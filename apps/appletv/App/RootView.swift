import SwiftUI

struct RootView: View {
    @Environment(Store.self) private var store

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            switch store.phase {
            case .starting: ProgressView()
            case .lost: LostView()
            case .find: FindView()
            case .join: JoinView()
            case .people: PeopleView()
            case .inside: MainView().id(store.person?.id)
            case .over: OverView()
            }
        }
    }
}

struct MainView: View {
    enum Tab: Hashable { case search, home, films, shows, live, settings }
    @Environment(Store.self) private var store
    @State private var tab = Tab.home

    var body: some View {
        @Bindable var store = store
        TabView(selection: $tab) {
            SearchView().tabItem { Image(systemName: "magnifyingglass").accessibilityLabel("Search") }.tag(Tab.search)
            ShelfView(place: .home).tabItem { Text("Home") }.tag(Tab.home)
            ShelfView(place: .films).tabItem { Text("Movies") }.tag(Tab.films)
            ShelfView(place: .shows).tabItem { Text("Shows") }.tag(Tab.shows)
            if store.hasLive { LiveView().tabItem { Text("Live TV") }.tag(Tab.live) }
            SettingsView().tabItem { Image(systemName: "gearshape").accessibilityLabel("Settings") }.tag(Tab.settings)
        }
        .fullScreenCover(item: $store.playing) { PlayerCover(playing: $0).environment(store) }
    }
}
