import SwiftUI

struct SettingsView: View {
    @Environment(Store.self) private var store
    @State private var sure = false

    var body: some View {
        HStack(spacing: 130) {
            VStack(spacing: 30) {
                Image("Mark").resizable().scaledToFit().frame(height: 150)
                Text("LectusPlay").font(.system(size: 50, weight: .bold))
                Text("Version \(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "")").foregroundStyle(Color.soft)
            }
            .frame(width: 560).accessibilityElement(children: .combine)
            VStack(alignment: .leading, spacing: 26) {
                if let p = store.person, !p.name.isEmpty {
                    HStack(spacing: 24) { Face(person: p, wide: 84); Text(p.name).font(.system(size: 38, weight: .semibold)) }
                    if store.people.count > 1 { Button { store.someoneElse() } label: { row("person.2.fill", "Someone else") } }
                }
                HStack(spacing: 24) {
                    Image(systemName: "house.fill").foregroundStyle(Color.lilac).frame(width: 84)
                    VStack(alignment: .leading) { Text(store.homeName); Text(store.home?.at.text ?? "").font(.system(size: 24)).foregroundStyle(Color.soft) }
                }
                .padding(.top, 20).accessibilityElement(children: .combine)
                Button { sure = true } label: { row("rectangle.portrait.and.arrow.right", "Sign out") }
            }
            .frame(width: 760, alignment: .leading)
        }
        .font(.system(size: 32)).frame(maxWidth: .infinity, maxHeight: .infinity)
        .alert("Sign out of \(store.homeName)?", isPresented: $sure) {
            Button("Sign out", role: .destructive) { Task { await store.signOut() } }
            Button("Stay", role: .cancel) {}
        } message: { Text("This Apple TV has to be let in again after that.") }
    }
    private func row(_ icon: String, _ words: String) -> some View { HStack(spacing: 24) { Image(systemName: icon).frame(width: 50); Text(words); Spacer() }.frame(maxWidth: .infinity).padding(.vertical, 8) }
}
