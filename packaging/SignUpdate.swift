// Publisher-only utility. No private material is written to files or stdout.
import CryptoKit
import Foundation
import Security

let arguments = CommandLine.arguments
func fail(_ text: String) -> Never {
    FileHandle.standardError.write(Data((text + "\n").utf8))
    exit(1)
}
let item: [String: Any] = [
    kSecClass as String: kSecClassGenericPassword,
    kSecAttrService as String: "org.covebrowser.desktop.release-v1",
    kSecAttrAccount as String: "TheSoftFactory/cove-browser",
    kSecAttrSynchronizable as String: false
]
func readKey(create: Bool) throws -> Curve25519.Signing.PrivateKey {
    var query = item
    query[kSecReturnData as String] = true
    var result: CFTypeRef?
    let code = SecItemCopyMatching(query as CFDictionary, &result)
    if code == errSecItemNotFound && create {
        let key = Curve25519.Signing.PrivateKey()
        var record = item
        record[kSecValueData as String] = key.rawRepresentation
        record[kSecAttrLabel as String] = "Cove update signing key"
        let status = SecItemAdd(record as CFDictionary, nil)
        guard status == errSecSuccess else { fail("Keychain save failed (\(status))") }
        return key
    }
    guard code == errSecSuccess, let bytes = result as? Data else {
        fail("Cove signing key unavailable in Keychain (\(code)).")
    }
    return try Curve25519.Signing.PrivateKey(rawRepresentation: bytes)
}
extension Data {
    var hex: String { self.map { String(format: "%02x", $0) }.joined() }
}
do {
    if arguments.count == 2 && arguments[1] == "init" {
        let key = try readKey(create: true)
        print(key.publicKey.rawRepresentation.hex)
        exit(0)
    }
    guard arguments.count == 6, arguments[1] == "sign" else {
        fail("Usage: CoveSign init | CoveSign sign PUBLIC_KEY VERSION PLATFORM ARTIFACT")
    }
    let key = try readKey(create: false)
    let pinned = try String(contentsOfFile: arguments[2], encoding: .utf8)
        .trimmingCharacters(in: .whitespacesAndNewlines)
    guard pinned == key.publicKey.rawRepresentation.hex else { fail("Wrong signing identity") }
    let artifact = URL(fileURLWithPath: arguments[5])
    let bytes = try Data(contentsOf: artifact, options: .mappedIfSafe)
    guard !bytes.isEmpty && bytes.count <= 64 * 1024 * 1024 else { fail("Invalid artifact size") }
    let manifest: [String: Any] = [
        "project": "TheSoftFactory/cove-browser",
        "format": 1,
        "version": arguments[3],
        "target": arguments[4],
        "asset": artifact.lastPathComponent,
        "bytes": bytes.count,
        "sha256": Data(SHA256.hash(data: bytes)).hex,
        "issued": Int(Date().timeIntervalSince1970)
    ]
    let payload = try JSONSerialization.data(withJSONObject: manifest, options: [.sortedKeys])
    let signature = try key.signature(for: payload)
    let envelope = ["payload": payload.hex, "signature": signature.hex]
    FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: envelope, options: [.sortedKeys]))
} catch {
    fail("Signing failed: \(error.localizedDescription)")
}
