import { useState } from "react";
import {
  FileUp,
  FolderUp,
  Send,
  Check,
  X,
  RotateCcw,
  ShieldCheck,
  Copy,
  ExternalLink,
  FolderOpen,
  Smartphone,
  Monitor,
  Laptop,
  Lock,
} from "lucide-react";
import {
  api,
  type DeviceInfo,
  type PrivateOfferRequest,
  type TransferProgress,
} from "../lib/api";
import {
  formatBytes,
  formatEta,
  formatRelativeTime,
  formatSpeed,
  osDisplayName,
} from "../lib/format";

export interface PrivateTextMessage {
  transfer_id: string;
  sender_id: string;
  sender_name: string;
  text: string;
  created_at: number;
}

interface PrivateDropViewProps {
  devices: DeviceInfo[];
  pendingOffers: PrivateOfferRequest[];
  transfers: TransferProgress[];
  privateTexts: PrivateTextMessage[];
  onGoDevices: () => void;
  onNotify: (msg: string) => void;
}

export function PrivateDropView({
  devices,
  pendingOffers,
  transfers,
  privateTexts,
  onGoDevices,
  onNotify,
}: PrivateDropViewProps) {
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [textInput, setTextInput] = useState("");
  const [sending, setSending] = useState(false);

  const onlineTrusted = devices.filter((d) => d.trusted && d.status === "connected");
  const privateTransfers = transfers.filter((t) => t.channel === "private");

  function toggleSelect(id: string) {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  }

  async function handleSendText() {
    if (!selectedIds.length || !textInput.trim()) return;
    setSending(true);
    try {
      await api.sendPrivateText(selectedIds, textInput);
      setTextInput("");
      onNotify(`Sent privately to ${selectedIds.length} device(s)`);
    } catch (e) {
      onNotify(`Send failed: ${e}`);
    } finally {
      setSending(false);
    }
  }

  async function handleSendFiles() {
    if (!selectedIds.length) return;
    const paths = await api.pickFiles();
    if (!paths.length) return;
    try {
      await api.sendPrivatePaths(selectedIds, paths);
    } catch (e) {
      onNotify(`Send failed: ${e}`);
    }
  }

  async function handleSendFolder() {
    if (!selectedIds.length) return;
    const folder = await api.pickFolder();
    if (!folder) return;
    try {
      await api.sendPrivatePaths(selectedIds, [folder]);
    } catch (e) {
      onNotify(`Send failed: ${e}`);
    }
  }

  function renderOsIcon(os: DeviceInfo["os"]) {
    if (os === "android" || os === "ios") return <Smartphone size={15} />;
    if (os === "macos") return <Laptop size={15} />;
    return <Monitor size={15} />;
  }

  return (
    <>
      <div className="view-header">
        <div>
          <h1 className="view-title">Private Drop</h1>
          <p className="view-desc">
            Send directly to paired devices. Requires pairing; never shown in Universal Drop.
          </p>
        </div>
        <span className="chip chip-warn">
          <Lock size={11} />
          Isolated Channel
        </span>
      </div>

      {pendingOffers.length > 0 && (
        <div className="panel panel-alert" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <div className="panel-heading" style={{ marginBottom: 0, color: "#fbbf24" }}>
            <span>Incoming Requests ({pendingOffers.length})</span>
          </div>
          {pendingOffers.map((offer) => (
            <div
              key={offer.transfer_id}
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 12,
                padding: "10px 12px",
                borderRadius: "var(--r-sm)",
                background: "var(--bg-canvas)",
                border: "1px solid var(--line-default)",
              }}
            >
              <div style={{ minWidth: 0 }}>
                <div className="row-title">{offer.title}</div>
                <div className="row-meta">
                  <span>{offer.sender_name} ({osDisplayName(offer.sender_os)})</span>
                  <span className="meta-sep">·</span>
                  <span className="mono">{formatBytes(offer.total_size)}</span>
                  {offer.file_count > 1 && (
                    <>
                      <span className="meta-sep">·</span>
                      <span>{offer.file_count} files</span>
                    </>
                  )}
                </div>
              </div>
              <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
                <button
                  className="btn btn-xs btn-red"
                  onClick={() => api.respondPrivateOffer(offer.transfer_id, true)}
                >
                  <Check size={12} />
                  Accept
                </button>
                <button
                  className="btn btn-xs"
                  onClick={() => api.respondPrivateOffer(offer.transfer_id, false)}
                >
                  <X size={12} />
                  Decline
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <div className="split-2">
        {/* Left: Recipient Selector */}
        <div className="panel" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <div className="panel-heading" style={{ marginBottom: 4 }}>
            <span>Recipients ({selectedIds.length})</span>
            {onlineTrusted.length > 0 && (
              <button
                className="btn btn-xs btn-subtle"
                onClick={() =>
                  setSelectedIds(
                    selectedIds.length === onlineTrusted.length
                      ? []
                      : onlineTrusted.map((d) => d.device_id)
                  )
                }
              >
                {selectedIds.length === onlineTrusted.length ? "Clear" : "All"}
              </button>
            )}
          </div>

          {onlineTrusted.length === 0 ? (
            <div className="quiet-empty" style={{ padding: "22px 8px" }}>
              <div className="quiet-empty-title">No paired devices online</div>
              <div className="quiet-empty-sub">Pair a device first to send privately.</div>
              <button className="btn btn-xs" style={{ marginTop: 4 }} onClick={onGoDevices}>
                Open Devices
              </button>
            </div>
          ) : (
            onlineTrusted.map((dev) => {
              const sel = selectedIds.includes(dev.device_id);
              return (
                <div
                  key={dev.device_id}
                  className={`peer-option ${sel ? "selected" : ""}`}
                  onClick={() => toggleSelect(dev.device_id)}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 9, minWidth: 0 }}>
                    <span style={{ color: sel ? "var(--lime)" : "var(--ink-3)" }}>
                      {renderOsIcon(dev.os)}
                    </span>
                    <div style={{ minWidth: 0 }}>
                      <div className="node-name">{dev.name}</div>
                      <div className="node-endpoint">
                        {dev.addresses[0]}{dev.rtt_ms != null ? ` · ${dev.rtt_ms}ms` : ""}
                      </div>
                    </div>
                  </div>
                  <div className={`check-box ${sel ? "checked" : ""}`}>
                    {sel && <Check size={11} strokeWidth={3} />}
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Right: Direct Send Panel + Transfers */}
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="panel" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div className="panel-heading" style={{ marginBottom: 0 }}>
              <span>Send Payload</span>
              <span className="mono" style={{ color: "var(--ink-3)" }}>
                {selectedIds.length === 0
                  ? "Select recipient"
                  : `${selectedIds.length} target${selectedIds.length === 1 ? "" : "s"}`}
              </span>
            </div>

            <div style={{ display: "flex", gap: 8 }}>
              <button
                className="btn btn-red"
                disabled={selectedIds.length === 0}
                onClick={handleSendFiles}
              >
                <FileUp size={14} />
                Send Files
              </button>
              <button
                className="btn"
                disabled={selectedIds.length === 0}
                onClick={handleSendFolder}
              >
                <FolderUp size={14} />
                Send Folder
              </button>
            </div>

            <div style={{ display: "flex", gap: 8 }}>
              <input
                className="field"
                placeholder="Private text or clipboard snippet..."
                value={textInput}
                onChange={(e) => setTextInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    handleSendText();
                  }
                }}
              />
              <button
                className="btn btn-red"
                disabled={sending || selectedIds.length === 0 || !textInput.trim()}
                onClick={handleSendText}
              >
                <Send size={13} />
                Send
              </button>
            </div>
          </div>

          {privateTexts.length > 0 && (
            <div className="feed-rows">
              {privateTexts.map((m) => (
                <div key={m.transfer_id} className="feed-row">
                  <div className="row-main">
                    <div className="row-meta">
                      <span className="chip chip-red">Private Text</span>
                      <span>{m.sender_name}</span>
                      <span className="meta-sep">·</span>
                      <span>{formatRelativeTime(m.created_at)}</span>
                    </div>
                    <div className="row-snippet" style={{ color: "var(--ink)" }}>{m.text}</div>
                  </div>
                  <button
                    className="btn btn-xs"
                    onClick={() => {
                      navigator.clipboard.writeText(m.text);
                      onNotify("Copied");
                    }}
                  >
                    <Copy size={12} />
                    Copy
                  </button>
                </div>
              ))}
            </div>
          )}

          {privateTransfers.length > 0 && (
            <div className="feed-rows">
              {privateTransfers.map((t) => {
                const pct =
                  t.total_bytes > 0 ? Math.min(100, (t.bytes_transferred / t.total_bytes) * 100) : 0;
                const active =
                  t.status === "transferring" ||
                  t.status === "pending_approval" ||
                  t.status === "queued";

                return (
                  <div key={t.transfer_id} className="feed-row">
                    <div className="row-main">
                      <div className="row-top">
                        <span className={`chip ${t.direction === "send" ? "chip-lime" : "chip-ok"}`}>
                          {t.direction === "send" ? "OUT" : "IN"}
                        </span>
                        <span className="row-title">{t.title}</span>
                        <span className="chip">{t.status.replace("_", " ")}</span>
                        {t.blake3_verified && (
                          <span className="chip chip-ok">
                            <ShieldCheck size={10} />
                            BLAKE3
                          </span>
                        )}
                      </div>
                      <div className="row-meta">
                        <span>{t.direction === "send" ? "To" : "From"} {t.peer_name}</span>
                        <span className="meta-sep">·</span>
                        <span className="mono">{formatBytes(t.total_bytes)}</span>
                        {t.error && (
                          <>
                            <span className="meta-sep">·</span>
                            <span style={{ color: "#ff6b72" }}>{t.error}</span>
                          </>
                        )}
                      </div>
                      {active && (
                        <div className="tx-bar-wrap">
                          <div className="tx-bar-track">
                            <div className="tx-bar-fill" style={{ width: `${pct}%` }} />
                          </div>
                          <div className="tx-bar-meta">
                            <span>
                              {t.status === "pending_approval"
                                ? "Awaiting acceptance..."
                                : `${formatBytes(t.bytes_transferred)} / ${formatBytes(t.total_bytes)} (${pct.toFixed(0)}%)`}
                            </span>
                            <span>
                              {formatSpeed(t.speed_bytes_per_sec)} {formatEta(t.eta_seconds)}
                            </span>
                          </div>
                        </div>
                      )}
                    </div>
                    <div className="row-actions">
                      {active && (
                        <button
                          className="btn btn-xs btn-danger-outline"
                          onClick={() => api.cancelTransfer(t.transfer_id)}
                        >
                          <X size={12} />
                        </button>
                      )}
                      {t.direction === "send" &&
                        (t.status === "failed" || t.status === "cancelled" || t.status === "declined") && (
                          <button
                            className="btn btn-xs"
                            onClick={() => api.retryPrivateTransfer(t.transfer_id)}
                          >
                            <RotateCcw size={12} />
                            Retry
                          </button>
                        )}
                      {t.status === "completed" && t.local_path && (
                        <>
                          <button
                            className="btn btn-xs btn-subtle btn-icon"
                            title="Open Folder"
                            onClick={() =>
                              api.revealInFolder(t.local_path!).catch((e) => onNotify(`Cannot open folder: ${e}`))
                            }
                          >
                            <FolderOpen size={13} />
                          </button>
                          <button
                            className="btn btn-xs"
                            onClick={() =>
                              api.openLocalFile(t.local_path!).catch((e) => onNotify(`Cannot open: ${e}`))
                            }
                          >
                            <ExternalLink size={12} />
                            Open
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
