import { useState } from "react";
import {
  Smartphone,
  Monitor,
  Laptop,
  ShieldCheck,
  ShieldOff,
  RefreshCw,
  Copy,
  Check,
  Wifi,
} from "lucide-react";
import { api, type DeviceInfo, type LocalNodeInfo } from "../lib/api";
import { formatRelativeTime, osDisplayName } from "../lib/format";

interface DevicesViewProps {
  localInfo: LocalNodeInfo | null;
  devices: DeviceInfo[];
  onRefreshLocal: (info: LocalNodeInfo) => void;
  onNotify: (msg: string) => void;
}

export function DevicesView({
  localInfo,
  devices,
  onRefreshLocal,
  onNotify,
}: DevicesViewProps) {
  const [manualIp, setManualIp] = useState("");
  const [manualPin, setManualPin] = useState("");
  const [qrUriInput, setQrUriInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [copiedUri, setCopiedUri] = useState(false);

  async function handleManualPair() {
    if (!manualIp.trim()) return;
    setBusy(true);
    try {
      const dev = await api.pairManual(manualIp.trim(), manualPin.trim() || undefined);
      setManualIp("");
      setManualPin("");
      onNotify(`Paired with ${dev.name}`);
    } catch (e) {
      onNotify(`Connection failed: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleQrPair() {
    if (!qrUriInput.trim()) return;
    setBusy(true);
    try {
      const dev = await api.pairQr(qrUriInput.trim());
      setQrUriInput("");
      onNotify(`Paired with ${dev.name}`);
    } catch (e) {
      onNotify(`Pairing failed: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handlePairDiscovered(deviceId: string) {
    setBusy(true);
    try {
      const dev = await api.pairDevice(deviceId);
      onNotify(`Paired with ${dev.name}`);
    } catch (e) {
      onNotify(`Pairing failed: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  function renderOsIcon(os: DeviceInfo["os"]) {
    if (os === "android" || os === "ios") return <Smartphone size={17} />;
    if (os === "macos") return <Laptop size={17} />;
    return <Monitor size={17} />;
  }

  return (
    <>
      <div className="view-header">
        <div>
          <h1 className="view-title">Devices</h1>
          <p className="view-desc">Local network discovery and pairing.</p>
        </div>
      </div>

      {/* Inline QR Studio + Manual Connect */}
      <div className="split-even">
        {localInfo && (
          <div className="panel" style={{ display: "flex", gap: 18, alignItems: "center" }}>
            <div
              style={{
                width: 152,
                height: 152,
                flexShrink: 0,
                borderRadius: "var(--r-sm)",
                border: "1px solid var(--line-default)",
                background: "#FFFFFF",
                padding: 8,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
              }}
              dangerouslySetInnerHTML={{
                __html: localInfo.qr_svg.replace(/width="[^"]*"/, 'width="134"').replace(/height="[^"]*"/, 'height="134"'),
              }}
            />

            <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", gap: 8 }}>
              <div className="panel-heading" style={{ marginBottom: 0 }}>
                <span>This Device</span>
                <button
                  className="btn btn-xs btn-subtle"
                  title="Rotate PIN"
                  onClick={async () => {
                    const updated = await api.rotatePin();
                    onRefreshLocal(updated);
                    onNotify("Rotated PIN");
                  }}
                >
                  <RefreshCw size={12} />
                </button>
              </div>
              <div style={{ fontSize: 15, fontWeight: 700, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                {localInfo.name}
              </div>
              <div className="mono" style={{ fontSize: 11.5, color: "var(--ink-2)" }}>
                {localInfo.local_ips[0]}:{localInfo.port}
              </div>
              <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
                <span style={{ fontSize: 11, color: "var(--ink-3)" }}>PIN</span>
                <span className="mono" style={{ fontSize: 20, fontWeight: 800, letterSpacing: "0.16em", color: "#fff" }}>
                  {localInfo.pairing_pin}
                </span>
              </div>
              <button
                className="btn btn-xs"
                onClick={() => {
                  navigator.clipboard.writeText(localInfo.pairing_uri);
                  setCopiedUri(true);
                  setTimeout(() => setCopiedUri(false), 1400);
                }}
              >
                {copiedUri ? <Check size={12} /> : <Copy size={12} />}
                {copiedUri ? "Copied URI" : "Copy Pairing URI"}
              </button>
            </div>
          </div>
        )}

        <div className="panel" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="panel-heading" style={{ marginBottom: 0 }}>
            <span>Direct Connect</span>
          </div>

          <div style={{ display: "flex", gap: 8 }}>
            <input
              className="field mono"
              placeholder="192.168.10.x:47821"
              value={manualIp}
              onChange={(e) => setManualIp(e.target.value)}
            />
            <input
              className="field mono"
              style={{ maxWidth: 108 }}
              placeholder="PIN"
              value={manualPin}
              onChange={(e) => setManualPin(e.target.value)}
            />
            <button
              className="btn btn-red"
              disabled={busy || !manualIp.trim()}
              onClick={handleManualPair}
            >
              Pair
            </button>
          </div>

          <div style={{ display: "flex", gap: 8 }}>
            <input
              className="field mono"
              placeholder="Paste raktakto://pair?... URI"
              value={qrUriInput}
              onChange={(e) => setQrUriInput(e.target.value)}
            />
            <button
              className="btn"
              disabled={busy || !qrUriInput.trim()}
              onClick={handleQrPair}
            >
              Verify
            </button>
          </div>

          <div className="mono" style={{ fontSize: 11, color: "var(--ink-3)" }}>
            FP {localInfo?.short_fingerprint ?? "—"}
          </div>
        </div>
      </div>

      {/* Discovered & Paired Devices Ledger */}
      {devices.length === 0 ? (
        <div className="quiet-empty">
          <Wifi size={20} strokeWidth={1.6} />
          <div className="quiet-empty-title">Listening on local network</div>
          <div className="quiet-empty-sub">
            Open Raktakto Drop on another device on the same Wi-Fi, or scan the QR code above.
          </div>
        </div>
      ) : (
        <div className="feed-rows">
          {devices.map((dev) => (
            <div key={dev.device_id} className="feed-row">
              <div
                className="row-thumb"
                style={{
                  width: 38,
                  height: 38,
                  color: dev.status === "connected" ? "var(--emerald)" : "var(--ink-3)",
                  cursor: "default",
                }}
              >
                {renderOsIcon(dev.os)}
              </div>

              <div className="row-main">
                <div className="row-top">
                  <span className="row-title">{dev.name}</span>
                  <span
                    className={`chip ${
                      dev.status === "connected"
                        ? "chip-ok"
                        : dev.status === "discovered"
                        ? "chip-warn"
                        : ""
                    }`}
                  >
                    {dev.status}
                  </span>
                  {dev.trusted ? (
                    <span className="chip chip-lime">
                      <ShieldCheck size={10} />
                      Private Paired
                    </span>
                  ) : dev.status === "connected" ? (
                    <span className="chip">Universal Auto-Sync</span>
                  ) : null}
                </div>
                <div className="row-meta">
                  <span>{osDisplayName(dev.os)}</span>
                  <span className="meta-sep">·</span>
                  <span className="mono">{dev.addresses[0] ?? "—"}:{dev.port}</span>
                  <span className="meta-sep">·</span>
                  <span className="mono">{dev.short_fingerprint}</span>
                  <span className="meta-sep">·</span>
                  <span className="mono">
                    {dev.rtt_ms != null ? `${dev.rtt_ms}ms` : formatRelativeTime(dev.last_seen)}
                  </span>
                </div>
              </div>

              <div className="row-actions">
                {dev.trusted ? (
                  <button
                    className="btn btn-xs btn-danger-outline"
                    onClick={async () => {
                      await api.revokeDevice(dev.device_id);
                      onNotify(`Revoked ${dev.name}`);
                    }}
                  >
                    <ShieldOff size={12} />
                    Revoke
                  </button>
                ) : (
                  <button
                    className="btn btn-xs btn-red"
                    disabled={busy}
                    onClick={() => handlePairDiscovered(dev.device_id)}
                  >
                    Pair for Private
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}
    </>
  );
}
