import CoreImage.CIFilterBuiltins
import SwiftUI

/// Home does not answer at the start.
struct LostView: View {
    @Environment(Store.self) private var store
    var body: some View {
        VStack(spacing: 0) {
            Notice(icon: "house", words: "\(store.homeName.isEmpty ? "Home" : store.homeName) does not answer. Is it switched on?") { Task { await store.start() } }.frame(height: 480)
            Button("Another Home") { store.leave() }
        }
        // In a task of its own: this page goes away as soon as the search begins, and would end it.
        .task { try? await Task.sleep(for: .seconds(15)); if !Task.isCancelled { Task { await store.start() } } }
    }
}

struct FindView: View {
    @Environment(Store.self) private var store
    @State private var found: [Found] = []
    @State private var typed = ""
    @State private var looked = false
    @State private var busy = false
    @State private var wrong = ""

    var body: some View {
        HStack(alignment: .top, spacing: 120) {
            VStack(alignment: .leading, spacing: 26) {
                Image("Mark").resizable().scaledToFit().frame(height: 96).accessibilityHidden(true)
                Text("Your films, shows and TV").font(.system(size: 60, weight: .bold))
                Text("LectusPlay Home is a small program on a computer that is always on. It has your films, and this Apple TV plays them.").foregroundStyle(Color.soft)
            }
            .frame(width: 680, alignment: .leading)
            VStack(alignment: .leading, spacing: 26) {
                if found.isEmpty {
                    HStack(spacing: 20) { ProgressView(); Text("Looking for LectusPlay Home") }.font(.headline)
                    if looked { Text("None found yet. Is it switched on, and in the same network? If this Apple TV asked about the local network, allow it in Settings, Apps, LectusPlay.").foregroundStyle(Color.soft) }
                }
                ForEach(found) { f in
                    Button { go(f.at) } label: {
                        HStack(spacing: 24) {
                            Image(systemName: "house.fill").foregroundStyle(Color.lilac)
                            VStack(alignment: .leading) { Text(f.name).lineLimit(1); Text(f.at.text).font(.caption).opacity(0.7) }
                            Spacer()
                        }.padding(.vertical, 10)
                    }
                }
                Text("Or type its address, such as 192.168.1.20").foregroundStyle(Color.soft).padding(.top, 20)
                TextField("Address", text: $typed).autocorrectionDisabled().onSubmit(type)
                if busy { ProgressView() } else if !wrong.isEmpty { Text(wrong).foregroundStyle(Color.lilac) }
            }
            .frame(width: 760, alignment: .leading)
        }
        .font(.system(size: 30)).frame(maxHeight: .infinity)
        .task {
            // The question about the local network may still be open the first time, so it goes on looking.
            while !Task.isCancelled {
                for await f in Finder.look() where !found.contains(where: { $0.id == f.id }) { found.append(f) }
                looked = true
                try? await Task.sleep(for: .seconds(4))
            }
        }
    }
    private func type() {
        guard !typed.trimmingCharacters(in: .whitespaces).isEmpty else { return }
        guard let at = Address(typed: typed) else { wrong = "This is no address. It looks like 192.168.1.20."; return }
        go(at)
    }
    private func go(_ at: Address) {
        busy = true; wrong = ""
        Task {
            do { try await store.choose(at) } catch {
                let t = Trouble.of(error)
                wrong = t.why == "library" ? "This Home runs on a phone or a TV and has no films. Use LectusPlay Home on a computer." : t.code == 0 ? "Nobody answers at \(at.text). Is LectusPlay Home switched on?" : "There is something else at \(at.text), not LectusPlay Home."
            }
            busy = false
        }
    }
}

/// Let in by a phone, by any device that is in, with a code, or with a name and a password.
struct JoinView: View {
    enum Way: Identifiable { case code, login; var id: Self { self } }
    @Environment(Store.self) private var store
    @State private var question: Question?
    @State private var words = ""
    @State private var logins = false
    @State private var way: Way?

    var body: some View {
        HStack(spacing: 110) {
            ZStack {
                RoundedRectangle(cornerRadius: 36).fill(question == nil ? Color.card : .white)
                if let q = question, let p = Self.squares(link(q)) { Image(decorative: p, scale: 1).interpolation(.none).resizable().padding(38) } else { ProgressView() }
            }
            .frame(width: 480, height: 480).accessibilityLabel("A code for your phone")
            VStack(alignment: .leading, spacing: 22) {
                if !store.note.isEmpty { Text(store.note).foregroundStyle(Color.lilac) }
                Text(words.isEmpty ? "Scan with your phone" : words).font(.system(size: 60, weight: .bold))
                if let q = question {
                    Text("Or press “Let it in” on any device where LectusPlay is open.").foregroundStyle(Color.soft)
                    HStack(spacing: 30) {
                        Text(q.match).font(.system(size: 96, weight: .bold).monospacedDigit())
                        Text("This number shows there too").foregroundStyle(Color.soft)
                    }
                }
                HStack(spacing: 24) {
                    Button { way = .code } label: { Label("Type a code", systemImage: "circle.grid.3x3.fill") }
                    if logins { Button { way = .login } label: { Label("Name and password", systemImage: "person.fill") } }
                }
                .padding(.top, 16)
                Button { store.leave() } label: { Label("Another Home", systemImage: "house") }
            }
            .frame(width: 900, alignment: .leading)
        }
        .font(.system(size: 32)).frame(maxWidth: .infinity, maxHeight: .infinity)
        .task { await ask() }
        .fullScreenCover(item: $way) { w in
            Group { switch w {
            case .code: Digits(title: "Type a code", under: "It is on a device that is in: Your devices, Add a device.", many: 6) { typed in
                guard let home = store.home else { return "" }
                do { let t = try await home.join(code: typed, store.device); way = nil; await store.joined(t); return nil } catch { let t = Trouble.of(error); return t.why == "code" ? "This code is not right, or it is over." : t.words }
            }
            case .login: LoginView { way = nil }
            } }.environment(store)
        }
    }
    private func link(_ q: Question) -> String { (q.at.flatMap { Address(typed: $0) } ?? store.home?.at).map { $0.base + "/a#" + q.ask } ?? "" }
    private static func squares(_ words: String) -> CGImage? {
        let f = CIFilter.qrCodeGenerator()
        f.message = Data(words.utf8); f.correctionLevel = "M"
        return f.outputImage.flatMap { CIContext().createCGImage($0, from: $0.extent) }
    }
    /// Asks to be let in, again and again until somebody does.
    private func ask() async {
        guard let home = store.home else { return }
        while !Task.isCancelled {
            var rest = 0.5
            do {
                let h = try await home.hello()
                logins = h.logins == true
                // The first one here makes the account of the admin, which nobody wants to do with a remote.
                if h.new == true { question = nil; words = "This Home is new. Open \(home.at.base) on a phone or a computer first."; rest = 4 } else {
                    let q = try await home.question(store.device)
                    question = q; words = ""
                    var state = "wait"
                    while state == "wait", !Task.isCancelled {
                        let a = try await home.answer(q)
                        state = a.state
                        if state == "yes" { await store.joined(a.token); return }
                    }
                    if state == "no" { question = nil; words = "Not let in"; rest = 4 }
                }
            } catch {
                if Task.isCancelled { return }
                let t = Trouble.of(error)
                question = nil
                // Away from home nobody is asked; a code and a password always work.
                words = t.why == "away" ? "Type a code, or sign in" : t.code == 429 ? "One moment" : t.words
                rest = t.code == 429 || t.why == "away" ? 15 : 4
            }
            try? await Task.sleep(for: .seconds(rest))
        }
    }
}

struct LoginView: View {
    @Environment(Store.self) private var store
    let done: () -> Void
    @State private var name = ""
    @State private var password = ""
    @State private var busy = false
    @State private var wrong = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            Text("Sign in").font(.system(size: 60, weight: .bold))
            Text("With the name and the password you have in LectusPlay.").foregroundStyle(Color.soft)
            TextField("Name", text: $name).textContentType(.username).autocorrectionDisabled()
            SecureField("Password", text: $password).textContentType(.password)
            HStack(spacing: 28) {
                Button("Sign in", action: go).buttonStyle(.borderedProminent).tint(.purple7).disabled(busy || name.isEmpty || password.isEmpty)
                if busy { ProgressView() }
            }
            Text(wrong.isEmpty ? " " : wrong).foregroundStyle(Color.lilac)
        }
        .font(.system(size: 30)).frame(width: 900).frame(maxWidth: .infinity, maxHeight: .infinity).background(Color.black.ignoresSafeArea())
    }
    private func go() {
        guard let home = store.home else { return }
        busy = true; wrong = ""
        Task {
            do { let l = try await home.login(name: name, password: password, store.device); done(); await store.joined(l.token, who: l.who) } catch {
                let t = Trouble.of(error)
                wrong = t.why == "login" ? "The name or the password is not right." : t.words
            }
            busy = false
        }
    }
}

/// So many digits. `done` gives nil when they were right, or a sentence.
struct Digits: View {
    let title: String
    var under = ""
    var many = 4
    var hidden = false
    let done: (String) async -> String?
    @State private var typed = ""
    @State private var wrong = ""
    @State private var busy = false

    var body: some View {
        HStack(spacing: 140) {
            VStack(alignment: .leading, spacing: 30) {
                Text(title).font(.system(size: 60, weight: .bold)).lineLimit(2)
                if !under.isEmpty { Text(under).foregroundStyle(Color.soft) }
                HStack(spacing: 18) {
                    ForEach(0..<many, id: \.self) { n in
                        Text(n < typed.count ? hidden ? "•" : String(Array(typed)[n]) : " ").font(.system(size: 50, weight: .bold).monospacedDigit())
                            .frame(width: 78, height: 98).background(Color.card, in: .rect(cornerRadius: 16))
                            .overlay { RoundedRectangle(cornerRadius: 16).stroke(n == typed.count ? Color.lilac : .clear, lineWidth: 3) }
                    }
                }
                .accessibilityElement().accessibilityLabel("\(typed.count) of \(many) digits")
                Text(wrong.isEmpty ? " " : wrong).foregroundStyle(Color.lilac)
            }
            .frame(width: 700, alignment: .leading)
            Grid(horizontalSpacing: 22, verticalSpacing: 22) {
                ForEach([["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], ["", "0", "erase"]], id: \.self) { row in
                    GridRow { ForEach(row, id: \.self) { k in
                        if k.isEmpty { Color.clear.frame(width: 120, height: 80).accessibilityHidden(true) } else {
                            Button { press(k) } label: { Group { if k == "erase" { Image(systemName: "delete.left").accessibilityLabel("Erase") } else { Text(k) } }.font(.system(size: 38, weight: .semibold)).frame(width: 90, height: 56) }
                        }
                    } }
                }
            }
        }
        .font(.system(size: 30)).frame(maxWidth: .infinity, maxHeight: .infinity).background(Color.black.ignoresSafeArea())
    }
    private func press(_ k: String) {
        guard !busy else { return }
        wrong = ""
        if k == "erase" { _ = typed.popLast() } else if typed.count < many { typed += k }
        guard typed.count == many else { return }
        busy = true
        Task { if let w = await done(typed) { wrong = w; typed = "" }; busy = false }
    }
}

struct PeopleView: View {
    @Environment(Store.self) private var store
    @State private var asked: Person?

    var body: some View {
        VStack(spacing: 70) {
            Text("Who is watching?").font(.system(size: 60, weight: .bold))
            LazyVGrid(columns: Array(repeating: GridItem(.fixed(260)), count: min(5, max(1, store.people.count))), spacing: 60) {
                ForEach(store.people) { p in
                    VStack(spacing: 24) {
                        Button { if p.pin == nil { store.ready(p) } else { asked = p } } label: { Face(person: p) }.buttonStyle(.card).accessibilityLabel(p.name + (p.pin == nil ? "" : ", with a PIN"))
                        HStack(spacing: 10) { Text(p.name).lineLimit(1); if p.pin != nil { Image(systemName: "lock.fill").font(.caption2) } }.foregroundStyle(Color.soft).accessibilityHidden(true)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .fullScreenCover(item: $asked) { p in PinView(person: p) { asked = nil; store.ready(p) } }
    }
}
struct PinView: View {
    let person: Person
    var under = ""
    let right: () -> Void
    var body: some View {
        Digits(title: person.name, under: under.isEmpty ? "PIN" : under, hidden: true) { typed in
            guard let pin = person.pin else { return nil }
            let ok = await Task.detached { Proof.pin(typed, salt: pin.salt, hash: pin.hash) }.value
            if ok { right() }
            return ok ? nil : "This PIN is not right."
        }
    }
}

/// The minutes of the day are used up, or it is too late in the evening.
struct OverView: View {
    @Environment(Store.self) private var store
    @State private var asks = false
    var body: some View {
        VStack(spacing: 50) {
            if let p = store.person { Face(person: p, wide: 250) }
            Text("That’s it for today").font(.system(size: 60, weight: .bold))
            HStack(spacing: 30) {
                Button("Someone else") { store.someoneElse() }
                // On a device of their own nobody knows the PIN of somebody else: then it is all zeros.
                if let pin = store.admin?.pin, pin.hash.contains(where: { $0 != "0" }) { Button { asks = true } label: { Label("30 minutes more", systemImage: "lock.fill") } }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .fullScreenCover(isPresented: $asks) { if let a = store.admin { PinView(person: a, under: "The PIN gives \(store.person?.name ?? "") 30 minutes more.") { asks = false; Task { await store.more() } } } }
    }
}
