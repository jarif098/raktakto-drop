import Foundation
import RaktaktoFFI
import UIKit

struct LocalNodeInfo: Codable {
    let device_id: String
    let name: String
    let os: String
    let fingerprint: String
    let short_fingerprint: String
    let local_ips: [String]
    let port: UInt16
    let pairing_pin: String
    let pairing_uri: String
}

struct DeviceInfo: Codable, Identifiable {
    var id: String { device_id }
    let device_id: String
    let name: String
    let os: String
    let fingerprint: String
    let short_fingerprint: String
    let addresses: [String]
    let port: UInt16
    let status: String
    let trusted: Bool
    let last_seen: Int64
    let rtt_ms: UInt32?
}

struct UniversalDropItem: Codable, Identifiable {
    let id: String
    let sender_id: String
    let sender_name: String
    let sender_os: String
    let kind: String
    let title: String
    let mime_type: String
    let total_size: UInt64
    let file_count: UInt32
    let text_content: String?
    let thumbnail_data_uri: String?
    let blake3: String?
    let created_at: Int64
    let local_path: String?
    let available_locally: Bool
}

struct TransferProgress: Codable, Identifiable {
    var id: String { transfer_id }
    let transfer_id: String
    let channel: String
    let direction: String
    let item_id: String?
    let peer_id: String
    let peer_name: String
    let title: String
    let kind: String
    let status: String
    let bytes_transferred: UInt64
    let total_bytes: UInt64
    let speed_bytes_per_sec: UInt64
    let blake3_verified: Bool
    let local_path: String?
    let error: String?
}

struct PrivateOfferRequest: Codable, Identifiable {
    var id: String { transfer_id }
    let transfer_id: String
    let sender_id: String
    let sender_name: String
    let sender_os: String
    let title: String
    let total_size: UInt64
    let file_count: UInt32
    let text_preview: String?
}

struct PairingRequestPrompt: Codable, Identifiable {
    var id: String { request_id }
    let request_id: String
    let device_id: String
    let device_name: String
    let os: String
    let short_fingerprint: String
    let verification_code: String
    let remote_addr: String
}

struct HistoryEntry: Codable, Identifiable {
    let id: String
    let channel: String
    let direction: String
    let peer_name: String
    let title: String
    let total_bytes: UInt64
    let status: String
    let blake3_verified: Bool
    let local_path: String?
}

struct AppSettings: Codable {
    var device_name: String
    var download_dir: String
    var incoming_policy: String
    var auto_accept_threshold_mb: UInt64
    var auto_download_small_images: Bool
    var enable_mdns: Bool
    var enable_udp_beacon: Bool
    var listen_port: UInt16
}

private struct Envelope<T: Decodable>: Decodable {
    let ok: Bool
    let data: T?
    let error: String?
}

@MainActor
final class RaktaktoCoreBridge: ObservableObject {
    static let shared = RaktaktoCoreBridge()

    @Published var localInfo: LocalNodeInfo?
    @Published var devices: [DeviceInfo] = []
    @Published var feed: [UniversalDropItem] = []
    @Published var transfers: [TransferProgress] = []
    @Published var history: [HistoryEntry] = []
    @Published var pendingOffers: [PrivateOfferRequest] = []
    @Published var pendingPairs: [PairingRequestPrompt] = []
    @Published var settings: AppSettings?
    @Published var bannerMessage: String?

    private var started = false

    func startIfNeeded() {
        guard !started else { return }
        started = true

        let fm = FileManager.default
        let docs = fm.urls(for: .documentDirectory, in: .userDomainMask).first!
        let dataDir = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
            .appendingPathComponent("RaktaktoDrop", isDirectory: true)
        let dlDir = docs.appendingPathComponent("Raktakto Drop", isDirectory: true)
        try? fm.createDirectory(at: dataDir, withIntermediateDirectories: true)
        try? fm.createDirectory(at: dlDir, withIntermediateDirectories: true)

        let cfg: [String: Any] = [
            "data_dir": dataDir.path,
            "download_dir": dlDir.path,
            "device_name": UIDevice.current.name,
            "os": "ios",
        ]
        guard let jsonData = try? JSONSerialization.data(withJSONObject: cfg),
              let cfgStr = String(data: jsonData, encoding: .utf8)
        else { return }

        let selfPtr = Unmanaged.passUnretained(self).toOpaque()
        let rawPtr = cfgStr.withCString { cStr in
            raktakto_start(cStr, { evPtr, ud in
                guard let evPtr, let ud else { return }
                let json = String(cString: evPtr)
                let bridge = Unmanaged<RaktaktoCoreBridge>.fromOpaque(ud).takeUnretainedValue()
                Task { @MainActor in bridge.handleEvent(json) }
            }, selfPtr)
        }
        if let rawPtr {
            defer { raktakto_free_string(rawPtr) }
            let resp = String(cString: rawPtr)
            if let decoded = decode(LocalNodeInfo.self, from: resp) {
                self.localInfo = decoded
            }
        }
        refreshAll()
    }

    func refreshAll() {
        Task.detached(priority: .userInitiated) {
            let devs: [DeviceInfo] = self.callSync(["op": "list_devices"]) ?? []
            let items: [UniversalDropItem] = self.callSync(["op": "list_universal_feed", "limit": 200]) ?? []
            let hist: [HistoryEntry] = self.callSync(["op": "list_history", "limit": 200]) ?? []
            let cfg: AppSettings? = self.callSync(["op": "get_settings"])
            await MainActor.run {
                self.devices = devs
                self.feed = items
                self.history = hist
                self.settings = cfg
            }
        }
    }

    func dropUniversalText(_ text: String) {
        execAsync(["op": "drop_universal_text", "text": text])
    }

    func dropUniversalPaths(_ paths: [String]) {
        execAsync(["op": "drop_universal_paths", "paths": paths])
    }

    func downloadUniversalItem(_ id: String) {
        execAsync(["op": "download_universal_item", "item_id": id])
    }

    func deleteUniversalItem(_ id: String) {
        execAsync(["op": "delete_universal_item", "item_id": id])
    }

    func sendPrivateText(peerIds: [String], text: String) {
        execAsync(["op": "send_private_text", "peer_ids": peerIds, "text": text])
    }

    func sendPrivatePaths(peerIds: [String], paths: [String]) {
        execAsync(["op": "send_private_paths", "peer_ids": peerIds, "paths": paths])
    }

    func respondPrivateOffer(_ id: String, accept: Bool) {
        pendingOffers.removeAll { $0.transfer_id == id }
        execAsync(["op": "respond_private_offer", "transfer_id": id, "accept": accept])
    }

    func pairQr(_ uri: String) {
        execAsync(["op": "pair_qr", "uri": uri])
    }

    func pairManual(address: String, pin: String?) {
        var cmd: [String: Any] = ["op": "pair_manual", "address": address]
        if let pin, !pin.isEmpty { cmd["pin"] = pin }
        execAsync(cmd)
    }

    func respondPair(_ requestId: String, accept: Bool) {
        pendingPairs.removeAll { $0.request_id == requestId }
        execAsync(["op": "respond_pair", "request_id": requestId, "accept": accept])
    }

    func revokeDevice(_ deviceId: String) {
        execAsync(["op": "revoke_device", "device_id": deviceId])
    }

    func rotatePin() {
        Task.detached {
            if let info: LocalNodeInfo = self.callSync(["op": "rotate_pin"]) {
                await MainActor.run { self.localInfo = info }
            }
        }
    }

    func updateSettings(_ cfg: AppSettings) {
        guard let data = try? JSONEncoder().encode(cfg),
              let obj = try? JSONSerialization.jsonObject(with: data)
        else { return }
        execAsync(["op": "update_settings", "settings": obj])
    }

    private func execAsync(_ dict: [String: Any]) {
        Task.detached {
            guard let data = try? JSONSerialization.data(withJSONObject: dict),
                  let json = String(data: data, encoding: .utf8)
            else { return }
            let rawPtr = json.withCString { raktakto_command($0) }
            if let rawPtr {
                let res = String(cString: rawPtr)
                raktakto_free_string(rawPtr)
                if let env = try? JSONDecoder().decode(Envelope<Bool>.self, from: Data(res.utf8)),
                   !env.ok, let err = env.error {
                    await MainActor.run { self.bannerMessage = err }
                }
            }
        }
    }

    nonisolated private func callSync<T: Decodable>(_ dict: [String: Any]) -> T? {
        guard let data = try? JSONSerialization.data(withJSONObject: dict),
              let json = String(data: data, encoding: .utf8),
              let rawPtr = json.withCString({ raktakto_command($0) })
        else { return nil }
        defer { raktakto_free_string(rawPtr) }
        return decode(T.self, from: String(cString: rawPtr))
    }

    nonisolated private func decode<T: Decodable>(_ type: T.Type, from raw: String) -> T? {
        let env = try? JSONDecoder().decode(Envelope<T>.self, from: Data(raw.utf8))
        return env?.ok == true ? env?.data : nil
    }

    private func handleEvent(_ json: String) {
        guard let data = json.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let type = obj["type"] as? String,
              let payloadObj = obj["payload"],
              let payloadData = try? JSONSerialization.data(withJSONObject: payloadObj)
        else { return }

        let dec = JSONDecoder()
        switch type {
        case "node_ready":
            if let v = try? dec.decode(LocalNodeInfo.self, from: payloadData) { localInfo = v }
        case "device_updated":
            if let v = try? dec.decode(DeviceInfo.self, from: payloadData) {
                if let idx = devices.firstIndex(where: { $0.device_id == v.device_id }) {
                    devices[idx] = v
                } else {
                    devices.insert(v, at: 0)
                }
            }
        case "device_removed":
            if let dict = payloadObj as? [String: String], let id = dict["device_id"] {
                devices.removeAll { $0.device_id == id }
            }
        case "universal_item_added":
            if let v = try? dec.decode(UniversalDropItem.self, from: payloadData),
               !feed.contains(where: { $0.id == v.id }) {
                feed.insert(v, at: 0)
            }
        case "universal_item_updated":
            if let v = try? dec.decode(UniversalDropItem.self, from: payloadData),
               let idx = feed.firstIndex(where: { $0.id == v.id }) {
                feed[idx] = v
            }
        case "universal_item_removed":
            if let dict = payloadObj as? [String: String], let id = dict["item_id"] {
                feed.removeAll { $0.id == id }
            }
        case "universal_feed_synced":
            refreshAll()
        case "transfer_updated":
            if let v = try? dec.decode(TransferProgress.self, from: payloadData) {
                if let idx = transfers.firstIndex(where: { $0.transfer_id == v.transfer_id }) {
                    transfers[idx] = v
                } else {
                    transfers.insert(v, at: 0)
                }
                if ["completed", "failed", "cancelled", "declined"].contains(v.status) {
                    refreshAll()
                }
            }
        case "private_offer_received":
            if let v = try? dec.decode(PrivateOfferRequest.self, from: payloadData) {
                pendingOffers.insert(v, at: 0)
            }
        case "pairing_requested":
            if let v = try? dec.decode(PairingRequestPrompt.self, from: payloadData) {
                pendingPairs.append(v)
            }
        default:
            break
        }
    }
}
