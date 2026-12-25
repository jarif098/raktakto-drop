mod c_api;
#[cfg(target_os = "android")]
mod jni_api;

use raktakto_core::{AppSettings, DeviceOs, DropChannel, EngineConfig, RaktaktoEngine};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tokio::runtime::Runtime;

pub use c_api::*;

struct GlobalHost {
    runtime: Runtime,
    engine: Mutex<Option<RaktaktoEngine>>,
}

static HOST: OnceLock<GlobalHost> = OnceLock::new();

fn host() -> &'static GlobalHost {
    HOST.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to build Tokio runtime for Raktakto FFI");
        GlobalHost {
            runtime,
            engine: Mutex::new(None),
        }
    })
}

#[derive(Debug, Deserialize)]
pub struct StartConfigDto {
    pub data_dir: String,
    pub download_dir: Option<String>,
    pub device_name: Option<String>,
    pub os: Option<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Serialize)]
struct FfiEnvelope<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::to_string(&FfiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
    })
    .unwrap_or_else(|e| err_json(&e.to_string()))
}

fn err_json(msg: &str) -> String {
    serde_json::to_string(&FfiEnvelope::<()> {
        ok: false,
        data: None,
        error: Some(msg.to_string()),
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization error"}"#.to_string())
}

pub(crate) fn start_engine_with_listener<F>(config_json: &str, on_event: F) -> String
where
    F: Fn(String) + Send + Sync + 'static,
{
    let dto: StartConfigDto = match serde_json::from_str(config_json) {
        Ok(d) => d,
        Err(e) => return err_json(&format!("invalid config JSON: {e}")),
    };

    let cfg = EngineConfig {
        data_dir: PathBuf::from(dto.data_dir),
        download_dir: dto.download_dir.map(PathBuf::from),
        device_name_override: dto.device_name,
        os_override: dto.os.as_deref().map(DeviceOs::from_str_loose),
        listen_port: dto.port,
        ..EngineConfig::default()
    };

    let h = host();
    // Shut down any existing instance cleanly before restarting
    if let Some(old) = h.engine.lock().unwrap().take() {
        old.shutdown();
    }

    let res = h.runtime.block_on(RaktaktoEngine::start(cfg));
    match res {
        Ok(engine) => {
            let info = engine.local_info();
            let mut rx = engine.subscribe();
            h.runtime.spawn(async move {
                while let Ok(ev) = rx.recv().await {
                    if let Ok(json) = serde_json::to_string(&ev) {
                        on_event(json);
                    }
                }
            });
            *h.engine.lock().unwrap() = Some(engine);
            ok_json(info)
        }
        Err(e) => err_json(&e.to_string()),
    }
}

pub(crate) fn shutdown_engine() {
    if let Some(h) = HOST.get() {
        if let Some(eng) = h.engine.lock().unwrap().take() {
            eng.shutdown();
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum CommandDto {
    LocalInfo,
    RotatePin,
    ListDevices,
    ListUniversalFeed {
        limit: Option<usize>,
    },
    ListHistory {
        channel: Option<DropChannel>,
        limit: Option<usize>,
    },
    ListActiveTransfers,
    ListPendingPrivateOffers,
    ListPendingPairRequests,
    GetSettings,
    UpdateSettings {
        settings: AppSettings,
    },
    PairQr {
        uri: String,
    },
    PairManual {
        address: String,
        pin: Option<String>,
    },
    PairDevice {
        device_id: String,
        pin: Option<String>,
    },
    RespondPair {
        request_id: String,
        accept: bool,
    },
    RevokeDevice {
        device_id: String,
    },
    DropUniversalText {
        text: String,
    },
    DropUniversalPaths {
        paths: Vec<String>,
    },
    DeleteUniversalItem {
        item_id: String,
    },
    DownloadUniversalItem {
        item_id: String,
        dest_dir: Option<String>,
    },
    SendPrivatePaths {
        peer_ids: Vec<String>,
        paths: Vec<String>,
    },
    SendPrivateText {
        peer_ids: Vec<String>,
        text: String,
    },
    RespondPrivateOffer {
        transfer_id: String,
        accept: bool,
    },
    CancelTransfer {
        transfer_id: String,
    },
    RetryPrivateTransfer {
        transfer_id: String,
    },
    ClearUniversalFeed,
    ClearHistory,
}

pub(crate) fn dispatch_command(command_json: &str) -> String {
    let h = host();
    let engine = {
        let guard = h.engine.lock().unwrap();
        match guard.as_ref() {
            Some(e) => e.clone(),
            None => return err_json("engine not started"),
        }
    };

    let cmd: CommandDto = match serde_json::from_str(command_json) {
        Ok(c) => c,
        Err(e) => return err_json(&format!("invalid command JSON: {e}")),
    };

    match cmd {
        CommandDto::LocalInfo => ok_json(engine.local_info()),
        CommandDto::RotatePin => ok_json(engine.rotate_pairing_pin()),
        CommandDto::ListDevices => ok_json(engine.list_devices()),
        CommandDto::ListUniversalFeed { limit } => {
            match engine.list_universal_feed(limit.unwrap_or(200)) {
                Ok(v) => ok_json(v),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::ListHistory { channel, limit } => {
            match engine.list_history(channel, limit.unwrap_or(200)) {
                Ok(v) => ok_json(v),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::ListActiveTransfers => ok_json(engine.list_active_transfers()),
        CommandDto::ListPendingPrivateOffers => ok_json(engine.list_pending_private_offers()),
        CommandDto::ListPendingPairRequests => ok_json(engine.list_pending_pair_requests()),
        CommandDto::GetSettings => ok_json(engine.get_settings()),
        CommandDto::UpdateSettings { settings } => {
            match h.runtime.block_on(engine.update_settings(settings)) {
                Ok(s) => ok_json(s),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::PairQr { uri } => match h.runtime.block_on(engine.pair_via_qr_uri(&uri)) {
            Ok(d) => ok_json(d),
            Err(e) => err_json(&e.to_string()),
        },
        CommandDto::PairManual { address, pin } => {
            match h.runtime.block_on(engine.pair_manual(&address, pin)) {
                Ok(d) => ok_json(d),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::PairDevice { device_id, pin } => {
            match h
                .runtime
                .block_on(engine.pair_discovered_device(&device_id, pin))
            {
                Ok(d) => ok_json(d),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::RespondPair { request_id, accept } => {
            match engine.respond_pairing_request(&request_id, accept) {
                Ok(()) => ok_json(true),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::RevokeDevice { device_id } => {
            match h.runtime.block_on(engine.revoke_device(&device_id)) {
                Ok(()) => ok_json(true),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::DropUniversalText { text } => {
            match h.runtime.block_on(engine.drop_universal_text(text)) {
                Ok(i) => ok_json(i),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::DropUniversalPaths { paths } => {
            let pbufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
            match h.runtime.block_on(engine.drop_universal_paths(pbufs)) {
                Ok(i) => ok_json(i),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::DeleteUniversalItem { item_id } => {
            match h.runtime.block_on(engine.delete_universal_item(&item_id)) {
                Ok(()) => ok_json(true),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::DownloadUniversalItem { item_id, dest_dir } => {
            match h
                .runtime
                .block_on(engine.download_universal_item(&item_id, dest_dir.map(PathBuf::from)))
            {
                Ok(p) => ok_json(p),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::SendPrivatePaths { peer_ids, paths } => {
            let pbufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
            match h
                .runtime
                .block_on(engine.send_private_paths(peer_ids, pbufs))
            {
                Ok(v) => ok_json(v),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::SendPrivateText { peer_ids, text } => {
            match h.runtime.block_on(engine.send_private_text(peer_ids, text)) {
                Ok(v) => ok_json(v),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::RespondPrivateOffer {
            transfer_id,
            accept,
        } => match engine.respond_private_offer(&transfer_id, accept) {
            Ok(()) => ok_json(true),
            Err(e) => err_json(&e.to_string()),
        },
        CommandDto::CancelTransfer { transfer_id } => {
            match h.runtime.block_on(engine.cancel_transfer(&transfer_id)) {
                Ok(()) => ok_json(true),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::RetryPrivateTransfer { transfer_id } => {
            match h
                .runtime
                .block_on(engine.retry_private_transfer(&transfer_id))
            {
                Ok(p) => ok_json(p),
                Err(e) => err_json(&e.to_string()),
            }
        }
        CommandDto::ClearUniversalFeed => match engine.clear_universal_feed() {
            Ok(()) => ok_json(true),
            Err(e) => err_json(&e.to_string()),
        },
        CommandDto::ClearHistory => match engine.clear_history() {
            Ok(()) => ok_json(true),
            Err(e) => err_json(&e.to_string()),
        },
    }
}
