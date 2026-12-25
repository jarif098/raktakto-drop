import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openPath, openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";

export type DeviceOs = "windows" | "linux" | "macos" | "android" | "ios" | "unknown";
export type ConnectionStatus = "discovered" | "connecting" | "connected" | "offline";
export type DropChannel = "universal" | "private";
export type DropContentKind =
  | "text" | "url" | "image" | "video" | "audio" | "pdf"
  | "document" | "archive" | "code" | "executable" | "folder" | "multi_file" | "binary";
export type TransferDirection = "send" | "receive";
export type TransferStatus =
  | "pending_approval" | "queued" | "transferring" | "verifying"
  | "completed" | "declined" | "cancelled" | "failed";
export type IncomingPolicy =
  | "always_ask" | "auto_accept_trusted" | "auto_accept_below_threshold" | "reject_all";

export interface ManifestFileEntry {
  rel_path: string;
  size: number;
  mime_type: string;
  blake3?: string | null;
}

export interface DeviceInfo {
  device_id: string;
  name: string;
  os: DeviceOs;
  fingerprint: string;
  short_fingerprint: string;
  addresses: string[];
  port: number;
  status: ConnectionStatus;
  trusted: boolean;
  last_seen: number;
  rtt_ms?: number | null;
}

export interface LocalNodeInfo {
  device_id: string;
  name: string;
  os: DeviceOs;
  fingerprint: string;
  short_fingerprint: string;
  local_ips: string[];
  port: number;
  pairing_pin: string;
  pairing_uri: string;
  qr_svg: string;
}

export interface UniversalDropItem {
  id: string;
  sender_id: string;
  sender_name: string;
  sender_os: DeviceOs;
  kind: DropContentKind;
  title: string;
  mime_type: string;
  total_size: number;
  file_count: number;
  files: ManifestFileEntry[];
  text_content?: string | null;
  thumbnail_data_uri?: string | null;
  blake3?: string | null;
  created_at: number;
  local_path?: string | null;
  available_locally: boolean;
  is_local_origin: boolean;
}

export interface TransferProgress {
  transfer_id: string;
  channel: DropChannel;
  direction: TransferDirection;
  item_id?: string | null;
  peer_id: string;
  peer_name: string;
  title: string;
  kind: DropContentKind;
  status: TransferStatus;
  bytes_transferred: number;
  total_bytes: number;
  files_completed: number;
  total_files: number;
  speed_bytes_per_sec: number;
  eta_seconds?: number | null;
  blake3_verified: boolean;
  blake3_hash?: string | null;
  local_path?: string | null;
  error?: string | null;
  created_at: number;
  updated_at: number;
}

export interface PrivateOfferRequest {
  transfer_id: string;
  sender_id: string;
  sender_name: string;
  sender_os: DeviceOs;
  kind: DropContentKind;
  title: string;
  mime_type: string;
  total_size: number;
  file_count: number;
  files: ManifestFileEntry[];
  text_preview?: string | null;
  created_at: number;
}

export interface PairingRequestPrompt {
  request_id: string;
  device_id: string;
  device_name: string;
  os: DeviceOs;
  fingerprint: string;
  short_fingerprint: string;
  verification_code: string;
  remote_addr: string;
}

export interface HistoryEntry {
  id: string;
  channel: DropChannel;
  direction: TransferDirection;
  peer_id: string;
  peer_name: string;
  title: string;
  kind: DropContentKind;
  total_bytes: number;
  status: TransferStatus;
  blake3_hash?: string | null;
  blake3_verified: boolean;
  local_path?: string | null;
  text_content?: string | null;
  error?: string | null;
  avg_speed_bps: number;
  created_at: number;
  completed_at?: number | null;
}

export interface AppSettings {
  device_name: string;
  download_dir: string;
  incoming_policy: IncomingPolicy;
  auto_accept_threshold_mb: number;
  auto_download_small_images: boolean;
  enable_mdns: boolean;
  enable_udp_beacon: boolean;
  listen_port: number;
}

export interface UpdateCheckResult {
  update_available: boolean;
  current_version: string;
  latest_version: string;
  release_url: string;
  release_notes: string;
  download_url?: string | null;
  asset_name?: string | null;
  asset_size: number;
}

export interface UpdateDownloadProgress {
  downloaded: number;
  total: number;
  percent: number;
}

export interface BzzhrUploadProgress {
  upload_id: string;
  filename: string;
  uploaded: number;
  total: number;
  percent: number;
  speed_bps: number;
  status: string;
}

export interface BzzhrUploadResult {
  upload_id: string;
  file_id: string;
  url: string;
  filename: string;
  size: number;
  note?: string | null;
  created_at: number;
}

export type AppEvent =
  | { type: "node_ready"; payload: LocalNodeInfo }
  | { type: "device_updated"; payload: DeviceInfo }
  | { type: "device_removed"; payload: { device_id: string } }
  | { type: "universal_item_added"; payload: UniversalDropItem }
  | { type: "universal_item_updated"; payload: UniversalDropItem }
  | { type: "universal_item_removed"; payload: { item_id: string } }
  | { type: "universal_feed_synced"; payload: { count: number } }
  | { type: "transfer_updated"; payload: TransferProgress }
  | { type: "private_offer_received"; payload: PrivateOfferRequest }
  | {
      type: "private_text_received";
      payload: {
        transfer_id: string;
        sender_id: string;
        sender_name: string;
        text: string;
        created_at: number;
      };
    }
  | { type: "pairing_requested"; payload: PairingRequestPrompt }
  | {
      type: "pairing_completed";
      payload: {
        device_id: string;
        device_name: string;
        accepted: boolean;
        reason?: string | null;
      };
    }
  | { type: "settings_updated"; payload: AppSettings }
  | { type: "error"; payload: { message: string } };

export const api = {
  getLocalInfo: () => invoke<LocalNodeInfo>("cmd_local_info"),
  rotatePin: () => invoke<LocalNodeInfo>("cmd_rotate_pin"),
  listDevices: () => invoke<DeviceInfo[]>("cmd_list_devices"),
  listUniversalFeed: () => invoke<UniversalDropItem[]>("cmd_list_universal_feed"),
  listHistory: (channel?: DropChannel | null) =>
    invoke<HistoryEntry[]>("cmd_list_history", { channel: channel ?? null }),
  listActiveTransfers: () => invoke<TransferProgress[]>("cmd_list_active_transfers"),
  listPendingOffers: () => invoke<PrivateOfferRequest[]>("cmd_list_pending_offers"),
  listPendingPairs: () => invoke<PairingRequestPrompt[]>("cmd_list_pending_pairs"),
  getSettings: () => invoke<AppSettings>("cmd_get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("cmd_update_settings", { settings }),

  pairQr: (uri: string) => invoke<DeviceInfo>("cmd_pair_qr", { uri }),
  pairManual: (address: string, pin?: string) =>
    invoke<DeviceInfo>("cmd_pair_manual", { address, pin: pin || null }),
  pairDevice: (deviceId: string, pin?: string) =>
    invoke<DeviceInfo>("cmd_pair_device", { deviceId, pin: pin || null }),
  respondPair: (requestId: string, accept: boolean) =>
    invoke<void>("cmd_respond_pair", { requestId, accept }),
  revokeDevice: (deviceId: string) => invoke<void>("cmd_revoke_device", { deviceId }),

  dropUniversalText: (text: string) =>
    invoke<UniversalDropItem>("cmd_drop_universal_text", { text }),
  dropUniversalPaths: (paths: string[]) =>
    invoke<UniversalDropItem>("cmd_drop_universal_paths", { paths }),
  dropUniversalBytes: (filename: string, bytesBase64: string) =>
    invoke<UniversalDropItem>("cmd_drop_universal_bytes", { filename, bytesBase64 }),
  deleteUniversalItem: (itemId: string) =>
    invoke<void>("cmd_delete_universal_item", { itemId }),
  downloadUniversalItem: (itemId: string, destDir?: string | null) =>
    invoke<TransferProgress>("cmd_download_universal_item", {
      itemId,
      destDir: destDir ?? null,
    }),

  sendPrivatePaths: (peerIds: string[], paths: string[]) =>
    invoke<TransferProgress[]>("cmd_send_private_paths", { peerIds, paths }),
  sendPrivateText: (peerIds: string[], text: string) =>
    invoke<TransferProgress[]>("cmd_send_private_text", { peerIds, text }),
  sendPrivateBytes: (peerIds: string[], filename: string, bytesBase64: string) =>
    invoke<TransferProgress[]>("cmd_send_private_bytes", {
      peerIds,
      filename,
      bytesBase64,
    }),
  respondPrivateOffer: (transferId: string, accept: boolean) =>
    invoke<void>("cmd_respond_private_offer", { transferId, accept }),
  cancelTransfer: (transferId: string) =>
    invoke<void>("cmd_cancel_transfer", { transferId }),
  retryPrivateTransfer: (transferId: string) =>
    invoke<TransferProgress>("cmd_retry_private_transfer", { transferId }),

  readTextPreview: (path: string) => invoke<string>("cmd_read_text_preview", { path }),
  clearUniversalFeed: () => invoke<void>("cmd_clear_universal_feed"),
  clearHistory: () => invoke<void>("cmd_clear_history"),
  checkUpdate: () => invoke<UpdateCheckResult>("cmd_check_update"),
  installUpdate: (downloadUrl: string, assetName: string) =>
    invoke<void>("cmd_install_update", { downloadUrl, assetName }),
  uploadBzzhr: (uploadId: string, path: string, note?: string, accountId?: string) =>
    invoke<BzzhrUploadResult>("cmd_upload_bzzhr", {
      uploadId,
      path,
      note: note || null,
      accountId: accountId || null,
    }),
  cancelBzzhr: (uploadId: string) =>
    invoke<void>("cmd_cancel_bzzhr", { uploadId }),

  pickFiles: async (): Promise<string[]> => {
    const res = await openDialog({ multiple: true, directory: false });
    if (!res) return [];
    return Array.isArray(res) ? res : [res];
  },
  pickFolder: async (): Promise<string | null> => {
    const res = await openDialog({ multiple: false, directory: true });
    if (!res) return null;
    return Array.isArray(res) ? res[0] ?? null : res;
  },
  openLocalFile: (path: string) => openPath(path),
  revealInFolder: (path: string) => revealItemInDir(path),
  openExternalUrl: (url: string) => openUrl(url),
  filePreviewUrl: (path: string) => convertFileSrc(path, "raktakto"),

  onCoreEvent: (handler: (ev: AppEvent) => void): Promise<UnlistenFn> =>
    listen<AppEvent>("raktakto://event", (e) => handler(e.payload)),
  onUpdateProgress: (handler: (p: UpdateDownloadProgress) => void): Promise<UnlistenFn> =>
    listen<UpdateDownloadProgress>("raktakto://update-progress", (e) => handler(e.payload)),
  onBzzhrProgress: (handler: (p: BzzhrUploadProgress) => void): Promise<UnlistenFn> =>
    listen<BzzhrUploadProgress>("raktakto://bzzhr-progress", (e) => handler(e.payload)),
  onOsFileDrop: (handler: (paths: string[]) => void): Promise<UnlistenFn> =>
    listen<{ paths: string[] }>("tauri://drag-drop", (e) => {
      if (e.payload?.paths?.length) handler(e.payload.paths);
    }),
  onOsDragEnter: (handler: (over: boolean) => void): Promise<UnlistenFn[]> =>
    Promise.all([
      listen("tauri://drag-enter", () => handler(true)),
      listen("tauri://drag-leave", () => handler(false)),
      listen("tauri://drag-drop", () => handler(false)),
    ]),
};
