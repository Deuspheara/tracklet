import Foundation
import Security
@preconcurrency import Shared

/// The shared code's vault in the Keychain. Values stay on this device and are readable after its
/// first unlock, so that the app can use them whenever the system starts it.
final class KeychainVault: Vault {
    private let service = Bundle.main.bundleIdentifier ?? "app.tavren.tracklet"

    func read(name: String) -> String? {
        var query = item(name)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &found) == errSecSuccess,
              let data = found as? Data
        else { return nil }
        return String(data: data, encoding: .utf8)
    }

    func write(name: String, value: String?) {
        guard let value else {
            SecItemDelete(item(name) as CFDictionary)
            return
        }
        let held: [String: Any] = [
            kSecValueData as String: Data(value.utf8),
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        let changed = SecItemUpdate(item(name) as CFDictionary, held as CFDictionary)
        if changed == errSecItemNotFound {
            SecItemAdd(item(name).merging(held) { _, new in new } as CFDictionary, nil)
        }
    }

    private func item(_ name: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: name,
        ]
    }
}
