import Foundation
import Security

/// The token is in the keychain of this Apple TV, all else in its settings.
@MainActor final class Kept: Keeper {
    subscript(_ k: String) -> String {
        get { UserDefaults.standard.string(forKey: k) ?? "" }
        set { UserDefaults.standard.set(newValue.isEmpty ? nil : newValue, forKey: k) }
    }
    private let place: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "app.lectusplay.home", kSecAttrAccount as String: "token"]
    var token: String {
        get {
            var out: CFTypeRef?
            SecItemCopyMatching(place.merging([kSecReturnData as String: true]) { $1 } as CFDictionary, &out)
            return (out as? Data).map { String(decoding: $0, as: UTF8.self) } ?? ""
        }
        set {
            SecItemDelete(place as CFDictionary)
            guard !newValue.isEmpty else { return }
            SecItemAdd(place.merging([kSecValueData as String: Data(newValue.utf8), kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 } as CFDictionary, nil)
        }
    }
}
