import Foundation

/// Where a Home is, written as Home itself writes it (docs/home.md, "Away from home"): "192.168.1.20:18333", or "https://films.example.org/lectusplay".
struct Address: Hashable, Sendable, Codable {
    static let port = 18333
    let text: String

    /// From what somebody typed, in any of the ways people type it.
    init?(typed: String) {
        let t = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, !t.contains(" "), let u = URLComponents(string: t.contains("://") ? t : "http://" + t), let host = u.host?.lowercased(), !host.isEmpty, let scheme = u.scheme?.lowercased() else { return nil }
        switch scheme {
        case "http": text = "\(host):\(u.port ?? Self.port)"
        case "https":
            var path = u.path
            for end in ["/tv/", "/tv", "/"] where path.hasSuffix(end) { path.removeLast(end.count) }
            text = "https://\(host)" + (u.port.map { $0 == 443 ? "" : ":\($0)" } ?? "") + path
        default: return nil
        }
    }
    /// What stands in front of every path.
    var base: String { text.hasPrefix("https://") ? text : "http://" + text }
}
