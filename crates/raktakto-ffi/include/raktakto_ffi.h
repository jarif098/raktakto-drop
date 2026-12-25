#ifndef RAKTAKTO_FFI_H
#define RAKTAKTO_FFI_H

#include <stdint.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Callback invoked on background thread whenever raktakto-core emits a JSON AppEvent. */
typedef void (*RaktaktoEventCallback)(const char *event_json, void *user_data);

/**
 * Initialize and start the shared Raktakto Drop Rust engine.
 * `config_json` fields: { "data_dir", "download_dir", "device_name", "os", "port" }
 * Returns JSON string: { "ok": true, "data": LocalNodeInfo } or { "ok": false, "error": "..." }.
 * Caller MUST free returned strings using `raktakto_free_string`.
 */
char *raktakto_start(const char *config_json, RaktaktoEventCallback callback, void *user_data);

/**
 * Execute any engine command asynchronously (blocked safely on the internal Tokio runtime)
 * and return JSON `{ "ok": true, "data": ... }` or `{ "ok": false, "error": "..." }`.
 *
 * Supported `command_json` ops:
 * - { "op": "local_info" }
 * - { "op": "rotate_pin" }
 * - { "op": "list_devices" }
 * - { "op": "list_universal_feed", "limit": 200 }
 * - { "op": "list_history", "channel": "universal" | "private" | null, "limit": 200 }
 * - { "op": "list_active_transfers" }
 * - { "op": "list_pending_private_offers" }
 * - { "op": "list_pending_pair_requests" }
 * - { "op": "get_settings" }
 * - { "op": "update_settings", "settings": AppSettings }
 * - { "op": "pair_qr", "uri": "raktakto://..." }
 * - { "op": "pair_manual", "address": "192.168.1.5:47821", "pin": "123456" }
 * - { "op": "pair_device", "device_id": "...", "pin": null }
 * - { "op": "respond_pair", "request_id": "...", "accept": true }
 * - { "op": "revoke_device", "device_id": "..." }
 * - { "op": "drop_universal_text", "text": "..." }
 * - { "op": "drop_universal_paths", "paths": ["..."] }
 * - { "op": "delete_universal_item", "item_id": "..." }
 * - { "op": "download_universal_item", "item_id": "...", "dest_dir": null }
 * - { "op": "send_private_paths", "peer_ids": ["..."], "paths": ["..."] }
 * - { "op": "send_private_text", "peer_ids": ["..."], "text": "..." }
 * - { "op": "respond_private_offer", "transfer_id": "...", "accept": true }
 * - { "op": "cancel_transfer", "transfer_id": "..." }
 * - { "op": "retry_private_transfer", "transfer_id": "..." }
 * - { "op": "clear_universal_feed" }
 * - { "op": "clear_history" }
 */
char *raktakto_command(const char *command_json);

/** Shutdown the Rust engine cleanly. */
void raktakto_shutdown(void);

/** Free any string allocated and returned by `raktakto_start` or `raktakto_command`. */
void raktakto_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* RAKTAKTO_FFI_H */
