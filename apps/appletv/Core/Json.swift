import Foundation

/// JSON as it comes and goes, for what has no type of its own here.
enum Json: Codable, Sendable, Equatable {
    case none, yes(Bool), number(Double), text(String), list([Json]), map([String: Json])

    init(from d: any Decoder) throws {
        let c = try d.singleValueContainer()
        if c.decodeNil() { self = .none }
        else if let b = try? c.decode(Bool.self) { self = .yes(b) }
        else if let n = try? c.decode(Double.self) { self = .number(n) }
        else if let t = try? c.decode(String.self) { self = .text(t) }
        else if let l = try? c.decode([Json].self) { self = .list(l) }
        else { self = .map(try c.decode([String: Json].self)) }
    }
    func encode(to e: any Encoder) throws {
        var c = e.singleValueContainer()
        switch self {
        case .none: try c.encodeNil()
        case .yes(let b): try c.encode(b)
        // Home reads places and sizes as whole numbers.
        case .number(let n): if n == n.rounded(), abs(n) < 9e15 { try c.encode(Int64(n)) } else { try c.encode(n) }
        case .text(let t): try c.encode(t)
        case .list(let l): try c.encode(l)
        case .map(let m): try c.encode(m)
        }
    }
    subscript(_ k: String) -> Json { if case .map(let m) = self { m[k] ?? .none } else { .none } }
    var text: String { if case .text(let t) = self { t } else { "" } }
    var yes: Bool { self == .yes(true) }
}
extension Json: ExpressibleByStringLiteral, ExpressibleByStringInterpolation, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral, ExpressibleByArrayLiteral, ExpressibleByDictionaryLiteral, ExpressibleByNilLiteral {
    init(stringLiteral v: String) { self = .text(v) }
    init(booleanLiteral v: Bool) { self = .yes(v) }
    init(integerLiteral v: Int) { self = .number(Double(v)) }
    init(arrayLiteral l: Json...) { self = .list(l) }
    init(dictionaryLiteral l: (String, Json)...) { self = .map(Dictionary(l) { $1 }) }
    init(nilLiteral: ()) { self = .none }
}
