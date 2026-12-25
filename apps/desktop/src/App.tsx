import { useCallback, useEffect, useState } from "react";
import { Upload, X, Copy, Check, Download } from "lucide-react";
import {
  api,
  type AppEvent,
  type AppSettings,
  type BzzhrUploadProgress,
  type BzzhrUploadResult,
  type DeviceInfo,
  type HistoryEntry,
  type LocalNodeInfo,
  type PairingRequestPrompt,
  type PrivateOfferRequest,
  type TransferProgress,
  type UniversalDropItem,
  type UpdateCheckResult,
  type UpdateDownloadProgress,
} from "./lib/api";
import { Titlebar } from "./components/Titlebar";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { UniversalDropView } from "./components/UniversalDropView";
import { PrivateDropView, type PrivateTextMessage } from "./components/PrivateDropView";
import { ShareLinkView } from "./components/ShareLinkView";
import { DevicesView } from "./components/DevicesView";
import { HistoryView } from "./components/HistoryView";
import { SettingsView } from "./components/SettingsView";
import { PreviewModal } from "./components/PreviewModal";
import { PairingPromptModal } from "./components/PairingPromptModal";
import { formatBytes } from "./lib/format";

export function App() {
  const [tab, setTab] = useState<NavTab>("universal");
  const [localInfo, setLocalInfo] = useState<LocalNodeInfo | null>(null);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [feed, setFeed] = useState<UniversalDropItem[]>([]);
  const [transfers, setTransfers] = useState<TransferProgress[]>([]);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [pendingOffers, setPendingOffers] = useState<PrivateOfferRequest[]>([]);
  const [pendingPairs, setPendingPairs] = useState<PairingRequestPrompt[]>([]);
  const [privateTexts, setPrivateTexts] = useState<PrivateTextMessage[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [previewItem, setPreviewItem] = useState<UniversalDropItem | null>(null);
  const [showQrModal, setShowQrModal] = useState(false);
  const [copiedUri, setCopiedUri] = useState(false);
  const [isDragOver, setIsDragOver] = useState(false);
  const [globalSearch, setGlobalSearch] = useState("");
  const [showNotifs, setShowNotifs] = useState(false);
  const [preparingUpload, setPreparingUpload] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [updateDownloading, setUpdateDownloading] = useState<UpdateDownloadProgress | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [bzzhrUploads, setBzzhrUploads] = useState<BzzhrUploadProgress[]>([]);
  const [bzzhrLinks, setBzzhrLinks] = useState<BzzhrUploadResult[]>(() => {
    try {
      const raw = localStorage.getItem("raktakto.bzzhr.links");
      return raw ? JSON.parse(raw) : [];
    } catch {
      return [];
    }
  });
  const [toasts, setToasts] = useState<{ id: number; msg: string }[]>([]);

  const notify = useCallback((msg: string) => {
    const id = Date.now() + Math.random();
    setToasts((prev) => [...prev.slice(-3), { id, msg }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  const refreshHistory = useCallback(async () => {
    try {
      setHistory(await api.listHistory(null));
    } catch {
      // ignore during startup
    }
  }, []);

  useEffect(() => {
    Promise.all([
      api.getLocalInfo(),
      api.listDevices(),
      api.listUniversalFeed(),
      api.listActiveTransfers(),
      api.listPendingOffers(),
      api.listPendingPairs(),
      api.getSettings(),
      api.listHistory(null),
    ])
      .then(([info, devs, items, txs, offers, pairs, cfg, hist]) => {
        setLocalInfo(info);
        setDevices(devs);
        setFeed(items);
        setTransfers(txs);
        setPendingOffers(offers);
        setPendingPairs(pairs);
        setSettings(cfg);
        setHistory(hist);
      })
      .catch((err) => notify(`Startup error: ${err}`));
  }, [notify]);

  useEffect(() => {
    let unlistenCore: (() => void) | null = null;
    api
      .onCoreEvent((ev: AppEvent) => {
        switch (ev.type) {
          case "node_ready":
            setLocalInfo(ev.payload);
            break;
          case "device_updated":
            setDevices((prev) => {
              const idx = prev.findIndex((d) => d.device_id === ev.payload.device_id);
              if (idx >= 0) {
                const next = [...prev];
                next[idx] = ev.payload;
                return next;
              }
              return [ev.payload, ...prev];
            });
            break;
          case "device_removed":
            setDevices((prev) => prev.filter((d) => d.device_id !== ev.payload.device_id));
            break;
          case "universal_item_added":
            setFeed((prev) =>
              prev.some((i) => i.id === ev.payload.id) ? prev : [ev.payload, ...prev]
            );
            break;
          case "universal_item_updated":
            setFeed((prev) =>
              prev.map((i) => (i.id === ev.payload.id ? ev.payload : i))
            );
            setPreviewItem((cur) => (cur && cur.id === ev.payload.id ? ev.payload : cur));
            break;
          case "universal_item_removed":
            setFeed((prev) => prev.filter((i) => i.id !== ev.payload.item_id));
            break;
          case "universal_feed_synced":
            api.listUniversalFeed().then(setFeed).catch(() => {});
            break;
          case "transfer_updated":
            setTransfers((prev) => {
              const idx = prev.findIndex((t) => t.transfer_id === ev.payload.transfer_id);
              if (idx >= 0) {
                const next = [...prev];
                next[idx] = ev.payload;
                return next;
              }
              return [ev.payload, ...prev];
            });
            if (
              ev.payload.status === "completed" ||
              ev.payload.status === "failed" ||
              ev.payload.status === "cancelled" ||
              ev.payload.status === "declined"
            ) {
              setPendingOffers((prev) =>
                prev.filter((o) => o.transfer_id !== ev.payload.transfer_id)
              );
              refreshHistory();
            }
            break;
          case "private_offer_received":
            setPendingOffers((prev) =>
              prev.some((o) => o.transfer_id === ev.payload.transfer_id)
                ? prev
                : [ev.payload, ...prev]
            );
            break;
          case "private_text_received":
            setPrivateTexts((prev) => [ev.payload, ...prev]);
            setPendingOffers((prev) =>
              prev.filter((o) => o.transfer_id !== ev.payload.transfer_id)
            );
            notify(`Private message from ${ev.payload.sender_name}`);
            refreshHistory();
            break;
          case "pairing_requested":
            setPendingPairs((prev) => [...prev, ev.payload]);
            break;
          case "pairing_completed":
            notify(
              ev.payload.accepted
                ? `Paired with ${ev.payload.device_name}`
                : `Pairing declined`
            );
            break;
          case "settings_updated":
            setSettings(ev.payload);
            break;
          case "error":
            notify(ev.payload.message);
            break;
        }
      })
      .then((fn) => {
        unlistenCore = fn;
      });
    return () => {
      if (unlistenCore) unlistenCore();
    };
  }, [notify, refreshHistory]);

  const checkForUpdates = useCallback(
    async (manual: boolean) => {
      try {
        const res = await api.checkUpdate();
        setUpdateInfo(res);
        if (res.update_available) {
          setUpdateDismissed(false);
          if (manual) notify(`Update v${res.latest_version} is available`);
        } else if (manual) {
          notify(`You're up to date (v${res.current_version})`);
        }
      } catch (err) {
        if (manual) notify(`${err}`);
      }
    },
    [notify]
  );

  const installAvailableUpdate = useCallback(async () => {
    if (!updateInfo?.download_url || !updateInfo.asset_name) {
      if (updateInfo?.release_url) {
        await api.openExternalUrl(updateInfo.release_url);
      }
      return;
    }
    setUpdateDownloading({ downloaded: 0, total: updateInfo.asset_size, percent: 0 });
    try {
      await api.installUpdate(updateInfo.download_url, updateInfo.asset_name);
    } catch (err) {
      setUpdateDownloading(null);
      notify(`Update failed: ${err}`);
    }
  }, [updateInfo, notify]);

  useEffect(() => {
    let unlistenProgress: (() => void) | null = null;
    let unlistenBzzhr: (() => void) | null = null;
    api.onUpdateProgress((p) => setUpdateDownloading(p)).then((fn) => {
      unlistenProgress = fn;
    });
    api.onBzzhrProgress((p) => {
      setBzzhrUploads((prev) => {
        if (p.status === "completed") {
          return prev.filter((x) => x.upload_id !== p.upload_id);
        }
        const idx = prev.findIndex((x) => x.upload_id === p.upload_id);
        if (idx >= 0) {
          const next = [...prev];
          next[idx] = p;
          return next;
        }
        return [p, ...prev];
      });
    }).then((fn) => {
      unlistenBzzhr = fn;
    });
    const timer = setTimeout(() => {
      checkForUpdates(false);
    }, 2500);
    return () => {
      clearTimeout(timer);
      if (unlistenProgress) unlistenProgress();
      if (unlistenBzzhr) unlistenBzzhr();
    };
  }, [checkForUpdates]);

  const startBzzhrUpload = useCallback(
    async (path: string, note?: string, accountId?: string) => {
      const uploadId = `bz-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      const fname = path.split(/[\\/]/).pop() || "file";
      setTab("share");
      setBzzhrUploads((prev) => [
        { upload_id: uploadId, filename: fname, uploaded: 0, total: 0, percent: 0, speed_bps: 0, status: "uploading" },
        ...prev,
      ]);
      try {
        const res = await api.uploadBzzhr(uploadId, path, note, accountId);
        setBzzhrLinks((prev) => {
          const next = [res, ...prev.filter((x) => x.file_id !== res.file_id)].slice(0, 100);
          localStorage.setItem("raktakto.bzzhr.links", JSON.stringify(next));
          return next;
        });
        navigator.clipboard.writeText(res.url).catch(() => {});
        notify(`Uploaded to bzzhr & copied: ${res.url}`);
      } catch (err) {
        setBzzhrUploads((prev) => prev.filter((x) => x.upload_id !== uploadId));
        notify(`${err}`);
      }
    },
    [notify]
  );

  const removeBzzhrLink = useCallback((fileId: string) => {
    setBzzhrLinks((prev) => {
      const next = prev.filter((x) => x.file_id !== fileId);
      localStorage.setItem("raktakto.bzzhr.links", JSON.stringify(next));
      return next;
    });
  }, []);

  useEffect(() => {
    let unlistenDrop: (() => void) | null = null;
    let unlistenHover: (() => void)[] = [];
    api
      .onOsFileDrop((paths) => {
        setIsDragOver(false);
        setTab("universal");
        setPreparingUpload(
          paths.length === 1
            ? paths[0].split(/[\\/]/).pop() || "file"
            : `${paths.length} files`
        );
        api
          .dropUniversalPaths(paths)
          .catch((e) => notify(`Drop failed: ${e}`))
          .finally(() => setPreparingUpload(null));
      })
      .then((fn) => {
        unlistenDrop = fn;
      });
    api.onOsDragEnter(setIsDragOver).then((fns) => {
      unlistenHover = fns;
    });
    return () => {
      if (unlistenDrop) unlistenDrop();
      unlistenHover.forEach((f) => f());
    };
  }, [notify]);

  useEffect(() => {
    const onPaste = async (e: ClipboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
      if (!e.clipboardData) return;
      for (const item of Array.from(e.clipboardData.items)) {
        if (item.type.startsWith("image/")) {
          const blob = item.getAsFile();
          if (blob) {
            e.preventDefault();
            const buf = new Uint8Array(await blob.arrayBuffer());
            let binary = "";
            for (let i = 0; i < buf.length; i++) binary += String.fromCharCode(buf[i]);
            const ext = item.type.split("/")[1] || "png";
            api
              .dropUniversalBytes(`clipboard-${Date.now()}.${ext}`, btoa(binary))
              .then(() => notify("Dropped pasted image"))
              .catch((err) => notify(`Paste failed: ${err}`));
            return;
          }
        }
      }
      const text = e.clipboardData.getData("text/plain");
      if (text && text.trim()) {
        e.preventDefault();
        api
          .dropUniversalText(text)
          .then(() => notify("Dropped pasted text"))
          .catch((err) => notify(`Paste failed: ${err}`));
      }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [notify]);

  // Universal Drop syncs automatically across ALL connected LAN peers (no pairing required).
  const connectedCount = devices.filter((d) => d.status === "connected").length;
  const pairedCount = devices.filter((d) => d.trusted).length;
  const activeTransfersCount = transfers.filter(
    (t) => t.status === "transferring" || t.status === "pending_approval"
  ).length;
  const alertsCount =
    pendingOffers.length +
    pendingPairs.length +
    (updateInfo?.update_available ? 1 : 0);

  return (
    <div className="window-frame">
      <Sidebar
        active={tab}
        onSelect={(t) => {
          setTab(t);
          setShowNotifs(false);
        }}
        localInfo={localInfo}
        connectedCount={connectedCount}
        pendingOffersCount={pendingOffers.length}
        activeTransfersCount={activeTransfersCount}
        bzzhrActiveCount={bzzhrUploads.length}
        updateAvailable={!!updateInfo?.update_available}
        onOpenQr={() => setShowQrModal(true)}
        onCheckUpdate={() => checkForUpdates(true)}
      />

      <div className="shell-main">
        <Titlebar
          localInfo={localInfo}
          connectedCount={connectedCount}
          totalDevices={devices.length}
          feedCount={feed.length}
          pairedCount={pairedCount}
          activeTransfersCount={activeTransfersCount}
          alertsCount={alertsCount}
          globalSearch={globalSearch}
          onSearchChange={setGlobalSearch}
          onToggleNotifs={() => setShowNotifs((v) => !v)}
          onOpenQr={() => setShowQrModal(true)}
        />

        <main className="workspace">
          {updateInfo?.update_available && !updateDismissed && (
            <div className="update-banner">
              <div className="update-banner-main">
                <span className="chip chip-warn">UPDATE v{updateInfo.latest_version}</span>
                <span style={{ fontSize: 12, color: "var(--ink)" }}>
                  {updateDownloading
                    ? `Downloading installer… ${updateDownloading.percent.toFixed(0)}% (${formatBytes(updateDownloading.downloaded)} / ${formatBytes(updateDownloading.total)})`
                    : `New version ready (installed v${updateInfo.current_version})`}
                </span>
              </div>
              {updateDownloading ? (
                <div className="tx-bar-track" style={{ width: 140 }}>
                  <div
                    className="tx-bar-fill"
                    style={{ width: `${Math.min(100, updateDownloading.percent)}%` }}
                  />
                </div>
              ) : (
                <div style={{ display: "flex", gap: 6 }}>
                  <button className="btn btn-xs btn-lime" onClick={installAvailableUpdate}>
                    <Download size={12} />
                    Update Now
                  </button>
                  <button
                    className="btn btn-xs btn-subtle btn-icon"
                    onClick={() => setUpdateDismissed(true)}
                  >
                    <X size={12} />
                  </button>
                </div>
              )}
            </div>
          )}

          {tab === "universal" && (
            <UniversalDropView
              localInfo={localInfo}
              devices={devices}
              items={feed}
              transfers={transfers}
              connectedCount={connectedCount}
              isDragOver={isDragOver}
              globalSearch={globalSearch}
              preparingUpload={preparingUpload}
              onPreparingChange={setPreparingUpload}
              onPreview={setPreviewItem}
              onShareBzzhr={(path) => startBzzhrUpload(path)}
              onGoDevices={() => setTab("devices")}
              onOpenQr={() => setShowQrModal(true)}
              onNotify={notify}
            />
          )}
          {tab === "private" && (
            <PrivateDropView
              devices={devices}
              pendingOffers={pendingOffers}
              transfers={transfers}
              privateTexts={privateTexts}
              onGoDevices={() => setTab("devices")}
              onNotify={notify}
            />
          )}
          {tab === "share" && (
            <ShareLinkView
              links={bzzhrLinks}
              activeUploads={bzzhrUploads}
              onStartUpload={startBzzhrUpload}
              onRemoveLink={removeBzzhrLink}
              onNotify={notify}
            />
          )}
          {tab === "devices" && (
            <DevicesView
              localInfo={localInfo}
              devices={devices}
              onRefreshLocal={setLocalInfo}
              onNotify={notify}
            />
          )}
          {tab === "history" && (
            <HistoryView entries={history} onRefresh={refreshHistory} onNotify={notify} />
          )}
          {tab === "settings" && (
            <SettingsView
              settings={settings}
              localInfo={localInfo}
              updateInfo={updateInfo}
              updateDownloading={updateDownloading}
              onCheckUpdate={() => checkForUpdates(true)}
              onInstallUpdate={installAvailableUpdate}
              onSettingsSaved={setSettings}
              onLocalRefreshed={setLocalInfo}
              onNotify={notify}
            />
          )}
        </main>
      </div>

      {showNotifs && (
        <div className="notif-popover">
          <div className="panel-heading" style={{ marginBottom: 2 }}>
            <span>Activity &amp; Alerts</span>
            <button className="btn btn-xs btn-subtle btn-icon" onClick={() => setShowNotifs(false)}>
              <X size={12} />
            </button>
          </div>
          {alertsCount === 0 ? (
            <div style={{ fontSize: 12, color: "var(--ink-3)", padding: "10px 4px" }}>
              No pending transfer or pairing requests.
            </div>
          ) : (
            <>
              {updateInfo?.update_available && (
                <div className="peer-option" onClick={installAvailableUpdate}>
                  <div>
                    <div className="node-name">Update v{updateInfo.latest_version}</div>
                    <div className="node-endpoint">Click to download and install</div>
                  </div>
                  <span className="chip chip-warn">NEW</span>
                </div>
              )}
              {pendingOffers.map((offer) => (
                <div
                  key={offer.transfer_id}
                  className="peer-option"
                  onClick={() => {
                    setTab("private");
                    setShowNotifs(false);
                  }}
                >
                  <div>
                    <div className="node-name">{offer.title}</div>
                    <div className="node-endpoint">
                      From {offer.sender_name} · {formatBytes(offer.total_size)}
                    </div>
                  </div>
                  <span className="chip chip-lime">OFFER</span>
                </div>
              ))}
              {pendingPairs.map((req) => (
                <div key={req.request_id} className="peer-option">
                  <div>
                    <div className="node-name">Pair: {req.device_name}</div>
                    <div className="node-endpoint">Code {req.verification_code}</div>
                  </div>
                  <span className="chip chip-warn">PAIR</span>
                </div>
              ))}
            </>
          )}
        </div>
      )}

      {isDragOver && (
        <div className="drag-overlay">
          <div className="drag-reticle">
            <Upload size={26} color="#E2F870" />
            <div style={{ fontSize: 18, fontWeight: 700 }}>Release to drop everywhere</div>
            <div style={{ fontSize: 12, color: "var(--ink-2)" }}>
              Files stream on demand when downloaded by other devices.
            </div>
          </div>
        </div>
      )}

      <PreviewModal item={previewItem} onClose={() => setPreviewItem(null)} onNotify={notify} />

      <PairingPromptModal
        prompt={pendingPairs[0] ?? null}
        onResolved={(rid) => setPendingPairs((prev) => prev.filter((p) => p.request_id !== rid))}
      />

      {showQrModal && localInfo && (
        <div className="modal-backdrop" onClick={() => setShowQrModal(false)}>
          <div className="modal-box" style={{ maxWidth: 380 }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <div style={{ fontWeight: 700, fontSize: 13 }}>Pair with {localInfo.name}</div>
              <button className="btn btn-subtle btn-icon" onClick={() => setShowQrModal(false)}>
                <X size={15} />
              </button>
            </div>
            <div className="modal-body" style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 14 }}>
              <div
                style={{
                  padding: 10,
                  borderRadius: "var(--r-md)",
                  border: "1px solid var(--line-default)",
                  background: "#FFFFFF",
                }}
                dangerouslySetInnerHTML={{ __html: localInfo.qr_svg }}
              />
              <div style={{ textAlign: "center" }}>
                <div className="mono" style={{ fontSize: 12, color: "var(--ink-2)" }}>
                  {localInfo.local_ips[0]}:{localInfo.port}
                </div>
                <div className="mono" style={{ fontSize: 22, fontWeight: 800, letterSpacing: "0.18em", marginTop: 3 }}>
                  {localInfo.pairing_pin}
                </div>
              </div>
              <button
                className="btn"
                style={{ width: "100%" }}
                onClick={() => {
                  navigator.clipboard.writeText(localInfo.pairing_uri);
                  setCopiedUri(true);
                  setTimeout(() => setCopiedUri(false), 1400);
                }}
              >
                {copiedUri ? <Check size={13} /> : <Copy size={13} />}
                {copiedUri ? "Copied" : "Copy Pairing URI"}
              </button>
            </div>
          </div>
        </div>
      )}

      <div className="toast-stack">
        {tab !== "private" &&
          pendingOffers.slice(0, 2).map((offer) => (
            <div key={offer.transfer_id} className="toast">
              <div style={{ fontWeight: 700, fontSize: 12.5, marginBottom: 3 }}>
                Private Drop from {offer.sender_name}
              </div>
              <div style={{ fontSize: 12, color: "var(--ink-2)", marginBottom: 9 }}>
                {offer.title} ({formatBytes(offer.total_size)})
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  className="btn btn-xs btn-red"
                  onClick={() => {
                    api.respondPrivateOffer(offer.transfer_id, true);
                    setTab("private");
                  }}
                >
                  Accept
                </button>
                <button
                  className="btn btn-xs"
                  onClick={() => api.respondPrivateOffer(offer.transfer_id, false)}
                >
                  Decline
                </button>
              </div>
            </div>
          ))}
        {toasts.map((t) => (
          <div key={t.id} className="toast">
            <div style={{ fontSize: 12.5 }}>{t.msg}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
