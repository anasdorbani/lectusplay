import Foundation

struct Found: Sendable, Identifiable, Hashable { var at: Address; var id, name: String; var new: Bool }

/// Looks for Homes in the network of this Apple TV: `hello` at every address beside its own.
enum Finder {
    /// The networks this device is in, as "192.168.1.", and its own last numbers. Only those of a home.
    static func networks() -> [String] {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return [] }
        defer { freeifaddrs(first) }
        var l: [String] = []
        for p in sequence(first: first, next: { $0?.pointee.ifa_next }) {
            guard let i = p?.pointee, let a = i.ifa_addr, a.pointee.sa_family == UInt8(AF_INET), i.ifa_flags & UInt32(IFF_UP) != 0, i.ifa_flags & UInt32(IFF_LOOPBACK | IFF_POINTOPOINT) == 0 else { continue }
            let n = a.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { UInt32(bigEndian: $0.pointee.sin_addr.s_addr) }
            let b = (n >> 24, n >> 16 & 255, n >> 8 & 255)
            guard b.0 == 10 || b.0 == 172 && (16...31).contains(b.1) || b.0 == 192 && b.1 == 168 else { continue }
            let net = "\(b.0).\(b.1).\(b.2)."
            if !l.contains(net) { l.append(net) }
        }
        return l
    }
    /// Each Home as soon as it answers, 64 addresses at a time.
    static func look(in networks: [String] = networks(), port: Int = Address.port) -> AsyncStream<Found> {
        AsyncStream { out in
            let t = Task {
                await withTaskGroup(of: Void.self) { g in
                    var left = networks.flatMap { n in (1...254).compactMap { Address(typed: "\(n)\($0):\(port)") } }[...]
                    func one() {
                        guard let at = left.popFirst() else { return }
                        g.addTask { if let h = try? await Home(at: at).hello(wait: 1) { out.yield(Found(at: at, id: h.id, name: h.name, new: h.new == true)) } }
                    }
                    for _ in 0..<64 { one() }
                    while await g.next() != nil, !Task.isCancelled { one() }
                    g.cancelAll()
                }
                out.finish()
            }
            out.onTermination = { _ in t.cancel() }
        }
    }
}
