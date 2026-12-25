import { useMemo, useState } from "react";
import {
  FileUp,
  FolderUp,
  ClipboardPaste,
  CornerDownLeft,
  Image as ImageIcon,
  Film,
  Music,
  Folder,
  FileArchive,
  FileCode2,
  Link2,
  FileText,
  File,
  Copy,
  Check,
  Download,
  ExternalLink,
  Eye,
  FolderOpen,
  Trash2,
  ShieldCheck,
  X,
  Plus,
  Smartphone,
  Monitor,
  Laptop,
  AlertTriangle,
  QrCode,
  Radio,
  CloudUpload,
} from "lucide-react";
import {
  api,
  type DeviceInfo,
  type LocalNodeInfo,
  type TransferProgress,
  type UniversalDropItem,
} from "../lib/api";
import {
  formatBytes,
  formatEta,
  formatRelativeTime,
  formatSpeed,
  kindLabel,
  osDisplayName,
} from "../lib/format";

interface UniversalDropViewProps {
  localInfo: LocalNodeInfo | null;
  devices: DeviceInfo[];
  items: UniversalDropItem[];
  transfers: TransferProgress[];
  connectedCount: number;
  isDragOver: boolean;
  globalSearch: string;
  preparingUpload: string | null;
  onPreparingChange: (label: string | null) => void;
  onPreview: (item: UniversalDropItem) => void;
  onShareBzzhr: (path: string) => void;
  onGoDevices: () => void;
  onOpenQr: () => void;
  onNotify: (msg: string) => void;
}

type FilterKey = "all" | "files" | "images" | "text" | "folders";

/** Computes deterministic peer coordinates across the right/center radar zone. */
function peerCoords(index: number, total: number): { x: number; y: number; angle: number } {
  if (total === 1) return { x: 71, y: 50, angle: 78 };
  const slots = [
    { x: 65, y: 24, angle: 38 },
    { x: 76, y: 46, angle: 95 },
    { x: 48, y: 22, angle: 332 },
    { x: 72, y: 60, angle: 126 },
    { x: 58, y: 62, angle: 162 },
    { x: 80, y: 26, angle: 56 },
  ];
  return slots[index % slots.length];
}

function SpeedArcGauge({ bps }: { bps: number }) {
  // Log-like visual scale up to 125 MB/s (1 Gbps LAN)
  const mbps = bps / (1024 * 1024);
  const ratio = bps <= 0 ? 0.04 : Math.min(1, mbps / 125);
  const radius = 32;
  const cx = 44;
  const cy = 44;
  const startAngle = 135;
  const sweep = 270;
  const toRad = (deg: number) => (deg * Math.PI) / 180;
  const arcPoint = (deg: number) => ({
    x: cx + radius * Math.cos(toRad(deg)),
    y: cy + radius * Math.sin(toRad(deg)),
  });
  const bgStart = arcPoint(startAngle);
  const bgEnd = arcPoint(startAngle + sweep);
  const valAngle = startAngle + sweep * ratio;
  const valEnd = arcPoint(valAngle);
  const largeBg = sweep > 180 ? 1 : 0;
  const largeVal = sweep * ratio > 180 ? 1 : 0;
  const needleTip = {
    x: cx + 24 * Math.cos(toRad(valAngle)),
    y: cy + 24 * Math.sin(toRad(valAngle)),
  };

  return (
    <div className="gauge-card">
      <div className="gauge-head">
        <span>Speed</span>
        <span className={`chip ${bps > 0 ? "chip-ok" : ""}`} style={{ padding: "1px 5px", fontSize: 9 }}>
          {bps > 0 ? "LIVE" : "IDLE"}
        </span>
      </div>
      <svg width="88" height="66" viewBox="0 0 88 76">
        <path
          d={`M ${bgStart.x} ${bgStart.y} A ${radius} ${radius} 0 ${largeBg} 1 ${bgEnd.x} ${bgEnd.y}`}
          fill="none"
          stroke="rgba(255,255,255,0.09)"
          strokeWidth="6"
          strokeLinecap="round"
        />
        <path
          d={`M ${bgStart.x} ${bgStart.y} A ${radius} ${radius} 0 ${largeVal} 1 ${valEnd.x} ${valEnd.y}`}
          fill="none"
          stroke={bps > 0 ? "#4ADE80" : "#E2F870"}
          strokeWidth="6"
          strokeLinecap="round"
        />
        <line
          x1={cx}
          y1={cy}
          x2={needleTip.x}
          y2={needleTip.y}
          stroke="#F4F4F2"
          strokeWidth="2"
          strokeLinecap="round"
        />
        <circle cx={cx} cy={cy} r="3.2" fill="#E2F870" />
      </svg>
      <div className="gauge-readout">
        {bps > 0 ? formatSpeed(bps).replace(" /s", "").replace("/s", "") : "0.0 MB"}
        <span className="gauge-unit">/s</span>
      </div>
    </div>
  );
}

function FillWaveGauge({
  percent,
  label,
  chipText,
  valueText,
  subText,
  footerValue,
  footerUnit,
}: {
  percent: number;
  label: string;
  chipText: string;
  valueText: string;
  subText: string;
  footerValue: string;
  footerUnit: string;
}) {
  const clamped = Math.max(8, Math.min(92, percent));
  // Liquid y from 64 (low) to 12 (high) inside r=29 circle centered at (44, 38)
  const fillY = 64 - (clamped / 100) * 50;
  return (
    <div className="gauge-card">
      <div className="gauge-head">
        <span>{label}</span>
        <span className="chip chip-warn" style={{ padding: "1px 5px", fontSize: 9 }}>
          {chipText}
        </span>
      </div>
      <svg width="88" height="66" viewBox="0 0 88 76">
        <defs>
          <clipPath id="raktakto-wave-clip">
            <circle cx="44" cy="38" r="29" />
          </clipPath>
        </defs>
        <circle cx="44" cy="38" r="30" fill="rgba(255,255,255,0.025)" stroke="rgba(255,255,255,0.1)" strokeWidth="1.5" />
        <g clipPath="url(#raktakto-wave-clip)">
          <path
            d={`M 0 ${fillY} Q 22 ${fillY - 4}, 44 ${fillY} T 88 ${fillY} L 88 80 L 0 80 Z`}
            fill="rgba(217, 154, 43, 0.28)"
          />
          <path
            d={`M 0 ${fillY + 2} Q 22 ${fillY + 6}, 44 ${fillY + 2} T 88 ${fillY + 2} L 88 80 L 0 80 Z`}
            fill="rgba(245, 158, 11, 0.42)"
          />
        </g>
        <text
          x="44"
          y="39"
          textAnchor="middle"
          fill="#F2F3F1"
          fontFamily="Cascadia Code, Consolas, monospace"
          fontSize="13"
          fontWeight="700"
        >
          {valueText}
        </text>
        <text
          x="44"
          y="51"
          textAnchor="middle"
          fill="#9A9E98"
          fontFamily="Cascadia Code, Consolas, monospace"
          fontSize="8.5"
        >
          {subText}
        </text>
      </svg>
      <div className="gauge-readout">
        {footerValue}
        <span className="gauge-unit">{footerUnit}</span>
      </div>
    </div>
  );
}

export function UniversalDropView({
  localInfo,
  devices,
  items,
  transfers,
  connectedCount,
  isDragOver,
  globalSearch,
  preparingUpload,
  onPreparingChange,
  onPreview,
  onShareBzzhr,
  onGoDevices,
  onOpenQr,
  onNotify,
}: UniversalDropViewProps) {
  const [textInput, setTextInput] = useState("");
  const [filter, setFilter] = useState<FilterKey>("all");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [showRoutes, setShowRoutes] = useState(true);
  const [showMap, setShowMap] = useState(true);
  const [selectedPeerId, setSelectedPeerId] = useState<string | null>(null);

  const activeUniversalTransfers = useMemo(
    () => transfers.filter((t) => t.channel === "universal" && t.status === "transferring"),
    [transfers]
  );

  const activeByItemId = useMemo(() => {
    const map = new Map<string, TransferProgress>();
    for (const t of activeUniversalTransfers) {
      if (t.item_id) map.set(t.item_id, t);
    }
    return map;
  }, [activeUniversalTransfers]);

  const counts = useMemo(() => {
    let files = 0, images = 0, text = 0, folders = 0;
    for (const i of items) {
      if (i.kind === "image") images++;
      if (i.kind === "text" || i.kind === "url") text++;
      else files++;
      if (i.kind === "folder" || i.kind === "multi_file") folders++;
    }
    return { all: items.length, files, images, text, folders };
  }, [items]);

  const filtered = useMemo(() => {
    const q = globalSearch.trim().toLowerCase();
    return items.filter((item) => {
      if (filter === "images" && item.kind !== "image") return false;
      if (filter === "text" && item.kind !== "text" && item.kind !== "url") return false;
      if (filter === "folders" && item.kind !== "folder" && item.kind !== "multi_file") return false;
      if (filter === "files" && (item.kind === "text" || item.kind === "url")) return false;
      if (q) {
        return (
          item.title.toLowerCase().includes(q) ||
          item.sender_name.toLowerCase().includes(q) ||
          (item.text_content ?? "").toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [items, filter, globalSearch]);

  const focusedTx = activeUniversalTransfers[0] ?? null;
  const focusedPeer =
    devices.find((d) => d.device_id === (selectedPeerId ?? focusedTx?.peer_id)) ??
    devices.find((d) => d.status === "connected") ??
    devices[0] ??
    null;

  const totalFeedBytes = useMemo(
    () => items.reduce((acc, i) => acc + (i.total_size || 0), 0),
    [items]
  );

  const txPct =
    focusedTx && focusedTx.total_bytes > 0
      ? Math.min(100, (focusedTx.bytes_transferred / focusedTx.total_bytes) * 100)
      : items.length > 0
      ? Math.min(100, Math.round((items.filter((i) => i.available_locally || i.kind === "text" || i.kind === "url").length / items.length) * 100))
      : 0;

  const compassAngle = useMemo(() => {
    if (!focusedPeer) return 315;
    const idx = devices.findIndex((d) => d.device_id === focusedPeer.device_id);
    return idx >= 0 ? peerCoords(idx, devices.length).angle : 315;
  }, [focusedPeer, devices]);

  const compassLabel = useMemo(() => {
    const dirs = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    return dirs[Math.round(((compassAngle % 360) + 360) % 360 / 45) % 8];
  }, [compassAngle]);

  async function handleSendText() {
    if (!textInput.trim()) return;
    setBusy(true);
    try {
      await api.dropUniversalText(textInput);
      setTextInput("");
      if (connectedCount === 0) {
        onNotify("Saved locally. Open Raktakto Drop on another Wi-Fi device to sync.");
      }
    } catch (e) {
      onNotify(`Drop failed: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function handlePickFiles() {
    const paths = await api.pickFiles();
    if (!paths.length) return;
    onPreparingChange(
      paths.length === 1
        ? paths[0].split(/[\\/]/).pop() || "file"
        : `${paths.length} files`
    );
    try {
      await api.dropUniversalPaths(paths);
      if (connectedCount === 0) {
        onNotify("Saved locally. Open Raktakto Drop on another Wi-Fi device to sync.");
      }
    } catch (e) {
      onNotify(`Drop failed: ${e}`);
    } finally {
      onPreparingChange(null);
    }
  }

  async function handlePickFolder() {
    const folder = await api.pickFolder();
    if (!folder) return;
    onPreparingChange(folder.split(/[\\/]/).pop() || "folder");
    try {
      await api.dropUniversalPaths([folder]);
    } catch (e) {
      onNotify(`Folder drop failed: ${e}`);
    } finally {
      onPreparingChange(null);
    }
  }

  async function handlePasteClipboard() {
    try {
      const text = await navigator.clipboard.readText();
      if (text && text.trim()) {
        await api.dropUniversalText(text);
        onNotify("Dropped clipboard text");
        return;
      }
    } catch {
      // fall through to image
    }
    try {
      const clipItems = await navigator.clipboard.read();
      for (const ci of clipItems) {
        const imgType = ci.types.find((t) => t.startsWith("image/"));
        if (imgType) {
          const blob = await ci.getType(imgType);
          const buf = new Uint8Array(await blob.arrayBuffer());
          let binary = "";
          for (let i = 0; i < buf.length; i++) binary += String.fromCharCode(buf[i]);
          const ext = imgType.split("/")[1] || "png";
          await api.dropUniversalBytes(`clipboard-${Date.now()}.${ext}`, btoa(binary));
          onNotify("Dropped clipboard image");
          return;
        }
      }
      onNotify("Clipboard is empty");
    } catch {
      onNotify("Press Ctrl+V to paste directly");
    }
  }

  async function handleCopyText(item: UniversalDropItem) {
    await navigator.clipboard.writeText(item.text_content ?? item.title);
    setCopiedId(item.id);
    setTimeout(() => setCopiedId((prev) => (prev === item.id ? null : prev)), 1400);
  }

  function renderIcon(kind: UniversalDropItem["kind"]) {
    switch (kind) {
      case "image": return <ImageIcon size={17} />;
      case "video": return <Film size={17} />;
      case "audio": return <Music size={17} />;
      case "folder": return <Folder size={17} />;
      case "archive": return <FileArchive size={17} />;
      case "code": return <FileCode2 size={17} />;
      case "url": return <Link2 size={17} />;
      case "text":
      case "pdf":
      case "document": return <FileText size={17} />;
      default: return <File size={17} />;
    }
  }

  function renderDeviceIcon(os: DeviceInfo["os"], size = 13) {
    if (os === "android" || os === "ios") return <Smartphone size={size} />;
    if (os === "macos") return <Laptop size={size} />;
    return <Monitor size={size} />;
  }

  const selfPos = { x: 55, y: 62 };

  return (
    <>
      {/* Header Row matching "Operations Dashboard" */}
      <div className="stage-header">
        <div>
          <h1 className="stage-title">Universal Drop</h1>
          <div className="stage-sub">
            <span className={`live-dot ${connectedCount > 0 ? "lime" : "idle"}`} />
            <span className="mono">
              {localInfo ? `${localInfo.local_ips[0] ?? "LAN"}:${localInfo.port}` : "Starting"}
            </span>
            <span>·</span>
            <span>
              {connectedCount === 0
                ? "Auto-sync ready on Wi-Fi (no pairing needed)"
                : `${connectedCount} ${connectedCount === 1 ? "device" : "devices"} synced`}
            </span>
          </div>
        </div>

        <div className="stage-actions">
          <button className="btn btn-lime" onClick={handlePickFiles}>
            <FileUp size={13} />
            Drop Files
          </button>
          <button className="btn" onClick={handlePickFolder}>
            <FolderUp size={13} />
            Folder
          </button>
          <button className="btn" onClick={handlePasteClipboard}>
            <ClipboardPaste size={13} />
            Paste
          </button>
        </div>
      </div>

      {/* Filter Pill Bar + Green Switch Toggles */}
      <div className="control-bar">
        <div className="pill-tabs">
          {(
            [
              ["all", "All"],
              ["files", "Files"],
              ["images", "Images"],
              ["text", "Text"],
              ["folders", "Folders"],
            ] as [FilterKey, string][]
          ).map(([key, label]) => (
            <button
              key={key}
              className={`pill-tab ${filter === key ? "active" : ""}`}
              onClick={() => setFilter(key)}
            >
              <span>{label}</span>
              <span className="pill-tab-num">{counts[key]}</span>
            </button>
          ))}
        </div>

        <div className="switch-cluster">
          <label className="switch-label" onClick={() => setShowRoutes((v) => !v)}>
            <span>Show routes</span>
            <span className={`toggle ${showRoutes ? "on" : ""}`} />
          </label>
          <label className="switch-label" onClick={() => setShowMap((v) => !v)}>
            <span>LAN map</span>
            <span className={`toggle ${showMap ? "on" : ""}`} />
          </label>
        </div>
      </div>

      {/* Showpiece Tactical LAN Map Stage */}
      {showMap && (
        <section className={`ops-stage ${isDragOver ? "drag-over" : ""}`}>
          {/* Topographic matte vector grid + live route arcs */}
          <svg
            className="ops-map-svg"
            viewBox="0 0 1000 420"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            {/* Dark subtle street/mesh geometry echoing reference map */}
            <g stroke="rgba(255,255,255,0.038)" strokeWidth="1.2" fill="none">
              <path d="M 0 120 L 240 165 L 490 95 L 740 155 L 1000 100" />
              <path d="M 0 230 L 180 205 L 410 265 L 670 210 L 1000 280" />
              <path d="M 0 330 L 290 310 L 540 345 L 820 295 L 1000 355" />
              <path d="M 210 0 L 260 150 L 195 420" />
              <path d="M 410 0 L 455 180 L 385 420" />
              <path d="M 605 0 L 555 210 L 645 420" />
              <path d="M 790 0 L 740 185 L 835 420" />
              <path d="M 910 0 L 885 240 L 950 420" />
            </g>
            <g stroke="rgba(255,255,255,0.022)" strokeWidth="6" fill="none">
              <path d="M 320 420 Q 480 290 660 210 T 1000 125" />
              <path d="M 120 420 L 340 245 L 540 320 L 760 80" />
            </g>

            {/* Concentric LAN signal rings centered on this device */}
            <g stroke="rgba(226,248,112,0.06)" strokeWidth="1" fill="none">
              <circle cx={selfPos.x * 10} cy={selfPos.y * 4.2} r="70" />
              <circle cx={selfPos.x * 10} cy={selfPos.y * 4.2} r="145" />
              <circle cx={selfPos.x * 10} cy={selfPos.y * 4.2} r="235" />
            </g>

            {/* Live Route Lines to Discovered/Connected LAN Peers */}
            {showRoutes &&
              devices.map((dev, i) => {
                const pos = peerCoords(i, devices.length);
                const isFocused = focusedPeer?.device_id === dev.device_id;
                const isConnected = dev.status === "connected";
                return (
                  <path
                    key={`route-${dev.device_id}`}
                    d={`M ${selfPos.x * 10} ${selfPos.y * 4.2} Q ${(selfPos.x + pos.x) * 5} ${Math.min(selfPos.y, pos.y) * 3.1}, ${pos.x * 10} ${pos.y * 4.2}`}
                    fill="none"
                    stroke={
                      isFocused
                        ? "#E2F870"
                        : isConnected
                        ? "rgba(74, 222, 128, 0.45)"
                        : "rgba(255,255,255,0.12)"
                    }
                    strokeWidth={isFocused ? 2.4 : 1.5}
                    strokeDasharray={isConnected ? undefined : "5 6"}
                  />
                );
              })}
          </svg>

          {/* Interactive Node Pins on the Radar */}
          <div className="ops-map-interactive">
            <button
              className="ops-peer-pin self"
              style={{ left: `${selfPos.x}%`, top: `${selfPos.y}%` }}
              onClick={() => setSelectedPeerId(null)}
              title="This Device"
            >
              <span className="ops-pin-halo">
                <span className="ops-pin-core">
                  <Radio size={12} />
                </span>
              </span>
              <span className="ops-pin-label">{localInfo?.name ?? "This PC"}</span>
            </button>

            {devices.map((dev, i) => {
              const pos = peerCoords(i, devices.length);
              const isSelected = focusedPeer?.device_id === dev.device_id;
              return (
                <button
                  key={dev.device_id}
                  className={`ops-peer-pin ${dev.status === "connected" ? "connected" : ""} ${
                    isSelected ? "active" : ""
                  }`}
                  style={{ left: `${pos.x}%`, top: `${pos.y}%` }}
                  onClick={() => setSelectedPeerId(dev.device_id)}
                  title={`${dev.name} (${dev.addresses[0] ?? "LAN"})`}
                >
                  <span className="ops-pin-halo">
                    <span className="ops-pin-core">{renderDeviceIcon(dev.os, 12)}</span>
                  </span>
                  <span className="ops-pin-label">{dev.name}</span>
                </button>
              );
            })}
          </div>

          {/* Floating Left Telemetry Glass Card (Haulix TX-4821-HX equivalent) */}
          <div className="ops-float-card">
            <div className="float-head">
              <div className="float-id-group">
                <div className="float-icon-well">
                  {focusedPeer ? renderDeviceIcon(focusedPeer.os, 16) : <Radio size={16} />}
                </div>
                <div style={{ minWidth: 0 }}>
                  <div className="float-title-row">
                    <span className="float-title">
                      {focusedTx
                        ? focusedTx.title
                        : focusedPeer
                        ? focusedPeer.name
                        : localInfo?.name ?? "Drop anything. It's everywhere."}
                    </span>
                    <span
                      className={`chip ${
                        focusedTx
                          ? "chip-lime"
                          : focusedPeer?.status === "connected" || connectedCount > 0
                          ? "chip-ok"
                          : ""
                      }`}
                    >
                      {focusedTx
                        ? focusedTx.direction === "send"
                          ? "SENDING"
                          : "RECEIVING"
                        : focusedPeer
                        ? focusedPeer.status.toUpperCase()
                        : "STANDBY"}
                    </span>
                  </div>
                  <div className="float-sub">
                    {focusedPeer
                      ? `${osDisplayName(focusedPeer.os)} · ${focusedPeer.addresses[0] ?? "LAN"}:${focusedPeer.port}`
                      : localInfo
                      ? `${localInfo.local_ips[0] ?? "LAN"}:${localInfo.port} · ${localInfo.short_fingerprint}`
                      : "Initializing QUIC endpoint"}
                  </div>
                </div>
              </div>
              {focusedTx && (
                <button
                  className="btn btn-xs btn-subtle btn-icon"
                  title="Cancel transfer"
                  onClick={() => api.cancelTransfer(focusedTx.transfer_id)}
                >
                  <X size={13} />
                </button>
              )}
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div className="float-route-row">
                <span style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                  {focusedTx
                    ? `${focusedTx.direction === "send" ? "Local" : focusedTx.peer_name} → ${
                        focusedTx.direction === "send" ? focusedTx.peer_name : "Local"
                      }`
                    : focusedPeer
                    ? `This PC → ${focusedPeer.name}`
                    : "Drop files anywhere on this canvas"}
                </span>
                <span className="mono" style={{ color: "var(--ink)", flexShrink: 0 }}>
                  {focusedTx
                    ? `${formatBytes(focusedTx.total_bytes)} · ${txPct.toFixed(0)}%`
                    : `${formatBytes(totalFeedBytes)} · ${items.length} ${items.length === 1 ? "item" : "items"}`}
                </span>
              </div>
              <div className="float-route-bar">
                <div className="float-route-fill" style={{ width: `${Math.max(focusedTx ? 4 : 0, txPct)}%` }} />
              </div>
              <div className="float-eta-row">
                <span>
                  {focusedTx
                    ? `ETA ${formatEta(focusedTx.eta_seconds) || "calculating"}`
                    : focusedPeer?.rtt_ms != null
                    ? `Latency ${focusedPeer.rtt_ms} ms`
                    : "mDNS · UDP 47822"}
                </span>
                <span>
                  {focusedTx
                    ? `${formatBytes(focusedTx.bytes_transferred)} done`
                    : `${connectedCount} online`}
                </span>
              </div>
            </div>

            <div className="gauge-pair">
              <SpeedArcGauge bps={focusedTx?.speed_bytes_per_sec ?? 0} />
              <FillWaveGauge
                percent={focusedTx ? txPct : items.length > 0 ? 34 : 10}
                label={focusedTx ? "Progress" : "Feed Size"}
                chipText={focusedTx ? `${txPct.toFixed(0)}%` : `${items.length}`}
                valueText={focusedTx ? `${txPct.toFixed(0)}%` : `${items.length}`}
                subText={focusedTx ? "DONE" : items.length === 1 ? "ITEM" : "ITEMS"}
                footerValue={
                  focusedTx
                    ? formatBytes(focusedTx.bytes_transferred)
                    : formatBytes(totalFeedBytes).split(" ")[0]
                }
                footerUnit={
                  focusedTx
                    ? ""
                    : ` ${formatBytes(totalFeedBytes).split(" ")[1] ?? "B"}`
                }
              />
            </div>

            {(preparingUpload || connectedCount === 0 || (focusedPeer && !focusedPeer.trusted)) && (
              <div className="float-notice">
                <AlertTriangle size={13} style={{ flexShrink: 0 }} />
                <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {preparingUpload ? (
                    <>
                      <strong>Preparing:</strong> {preparingUpload}
                    </>
                  ) : connectedCount === 0 ? (
                    <>
                      <strong>Waiting:</strong> open app on another Wi-Fi device
                    </>
                  ) : (
                    <>
                      <strong>Universal live.</strong> Pair in Devices for Private Drop.
                    </>
                  )}
                </span>
              </div>
            )}
          </div>

          {/* Top-Right Metallic Compass / LAN Orientation Dial */}
          <div className="compass-dial" aria-hidden="true">
            <div className="compass-inner">
              <div className="compass-needle" style={{ transform: `rotate(${compassAngle}deg)` }}>
                <svg width="72" height="72" viewBox="0 0 72 72">
                  <polygon points="36,4 40,12 32,12" fill="#E5484D" />
                </svg>
              </div>
              <span className="compass-label">{compassLabel}</span>
              <span className="compass-sub">{connectedCount > 0 ? "QUIC" : "SCAN"}</span>
            </div>
          </div>

          {/* Bottom-Right Vertical Circular Action Stack */}
          <div className="ops-fab-stack">
            <button className="ops-fab-btn primary" title="Drop Files" onClick={handlePickFiles}>
              <Plus size={16} />
            </button>
            <button className="ops-fab-btn" title="Drop Folder" onClick={handlePickFolder}>
              <FolderUp size={15} />
            </button>
            <button className="ops-fab-btn" title="Paste Clipboard" onClick={handlePasteClipboard}>
              <ClipboardPaste size={15} />
            </button>
            <button className="ops-fab-btn" title="Pairing QR" onClick={onOpenQr}>
              <QrCode size={15} />
            </button>
          </div>

          {/* Integrated Bottom Quick-Drop Composer */}
          <div>
            <div className="ops-composer-bar">
              <span className="composer-prompt">&gt;</span>
              <input
                className="composer-input"
                placeholder="Drop text, code, or a link — appears on every Wi-Fi device..."
                value={textInput}
                onChange={(e) => setTextInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault();
                    handleSendText();
                  }
                }}
              />
              <button
                className="btn btn-lime btn-xs"
                disabled={busy || !textInput.trim()}
                onClick={handleSendText}
              >
                Drop
                <CornerDownLeft size={12} />
              </button>
            </div>
            <div className="ops-stage-footer-hint">
              <span>Drag files or folders onto window · Ctrl+V to paste</span>
              <span>Channel 0x02 · BLAKE3 verified</span>
            </div>
          </div>
        </section>
      )}

      {/* Active Upload / Transfer Stack (visible even when map is collapsed) */}
      {(preparingUpload || activeUniversalTransfers.length > 0) && (
        <div className="upload-bar-stack">
          {preparingUpload && (
            <div className="upload-bar-card">
              <div className="upload-bar-head">
                <span className="chip chip-warn">UPLOADING</span>
                <span className="upload-bar-title">{preparingUpload}</span>
                <span className="mono" style={{ fontSize: 11, color: "var(--ink-2)" }}>
                  Hashing &amp; syncing...
                </span>
              </div>
              <div className="tx-bar-track upload-bar-track-lg">
                <div className="tx-bar-fill tx-bar-indeterminate" />
              </div>
            </div>
          )}

          {activeUniversalTransfers.map((tx) => {
            const pct =
              tx.total_bytes > 0
                ? Math.min(100, (tx.bytes_transferred / tx.total_bytes) * 100)
                : 0;
            const isUpload = tx.direction === "send";
            return (
              <div key={tx.transfer_id} className="upload-bar-card">
                <div className="upload-bar-head">
                  <span className={`chip ${isUpload ? "chip-lime" : "chip-ok"}`}>
                    {isUpload ? "UPLOADING" : "DOWNLOADING"}
                  </span>
                  <span className="upload-bar-title">{tx.title}</span>
                  <span className="mono" style={{ fontSize: 11, color: "var(--ink)" }}>
                    {pct.toFixed(0)}%
                  </span>
                  <button
                    className="btn btn-xs btn-danger-outline"
                    onClick={() => api.cancelTransfer(tx.transfer_id)}
                  >
                    <X size={11} />
                  </button>
                </div>
                <div className="tx-bar-track upload-bar-track-lg">
                  <div className="tx-bar-fill" style={{ width: `${pct}%` }} />
                </div>
                <div className="tx-bar-meta">
                  <span>
                    {isUpload ? "To" : "From"} {tx.peer_name} · {formatBytes(tx.bytes_transferred)} /{" "}
                    {formatBytes(tx.total_bytes)}
                  </span>
                  <span>
                    {formatSpeed(tx.speed_bytes_per_sec)} {formatEta(tx.eta_seconds)}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Synchronized Feed Rows */}
      {filtered.length === 0 ? (
        <div className="quiet-empty">
          <div className="quiet-empty-title">
            {items.length === 0 ? "Nothing in the feed yet" : "No matching items"}
          </div>
          <div className="quiet-empty-sub">
            {connectedCount === 0
              ? "Open Raktakto Drop on another device on the same Wi-Fi to sync automatically."
              : "Items dropped from any device on your Wi-Fi appear here automatically."}
          </div>
          {connectedCount === 0 && (
            <button className="btn btn-xs" style={{ marginTop: 4 }} onClick={onGoDevices}>
              <Plus size={12} />
              Manage Devices
            </button>
          )}
        </div>
      ) : (
        <div className="feed-rows">
          {filtered.map((item) => {
            const activeTx = activeByItemId.get(item.id);
            const pct =
              activeTx && activeTx.total_bytes > 0
                ? Math.min(100, (activeTx.bytes_transferred / activeTx.total_bytes) * 100)
                : 0;
            const isTextLike = item.kind === "text" || item.kind === "url";

            return (
              <div key={item.id} className="feed-row">
                <div
                  className={`row-thumb ${item.thumbnail_data_uri ? "is-image" : ""}`}
                  title="Preview"
                  onClick={() => onPreview(item)}
                >
                  {item.thumbnail_data_uri ? (
                    <img src={item.thumbnail_data_uri} alt={item.title} />
                  ) : (
                    renderIcon(item.kind)
                  )}
                </div>

                <div className="row-main">
                  <div className="row-top">
                    <span className="row-title">{item.title}</span>
                    <span className="chip">{kindLabel(item.kind)}</span>
                    {item.available_locally && !isTextLike && (
                      <span className="chip chip-ok">Local</span>
                    )}
                    {item.blake3 && (
                      <span className="chip" title={`BLAKE3: ${item.blake3}`}>
                        <ShieldCheck size={10} />
                        Verified
                      </span>
                    )}
                  </div>

                  {isTextLike && item.text_content && (
                    <div className="row-snippet">{item.text_content}</div>
                  )}

                  <div className="row-meta">
                    <span className="mono">{formatBytes(item.total_size)}</span>
                    {item.file_count > 1 && (
                      <>
                        <span className="meta-sep">·</span>
                        <span>{item.file_count} files</span>
                      </>
                    )}
                    <span className="meta-sep">·</span>
                    <span>
                      {item.sender_name} ({osDisplayName(item.sender_os)})
                    </span>
                    <span className="meta-sep">·</span>
                    <span>{formatRelativeTime(item.created_at)}</span>
                  </div>

                  {activeTx && (
                    <div className="tx-bar-wrap">
                      <div className="tx-bar-track">
                        <div className="tx-bar-fill" style={{ width: `${pct}%` }} />
                      </div>
                      <div className="tx-bar-meta">
                        <span>
                          {activeTx.direction === "send" ? "Uploading" : "Downloading"} ·{" "}
                          {formatBytes(activeTx.bytes_transferred)} / {formatBytes(activeTx.total_bytes)} ({pct.toFixed(0)}%)
                        </span>
                        <span>
                          {formatSpeed(activeTx.speed_bytes_per_sec)} {formatEta(activeTx.eta_seconds)}
                        </span>
                      </div>
                    </div>
                  )}
                </div>

                <div className="row-actions">
                  {activeTx ? (
                    <button
                      className="btn btn-xs btn-danger-outline"
                      onClick={() => api.cancelTransfer(activeTx.transfer_id)}
                    >
                      <X size={12} />
                      Cancel
                    </button>
                  ) : (
                    <>
                      {isTextLike ? (
                        <>
                          <button className="btn btn-xs" onClick={() => handleCopyText(item)}>
                            {copiedId === item.id ? <Check size={12} /> : <Copy size={12} />}
                            {copiedId === item.id ? "Copied" : "Copy"}
                          </button>
                          {item.kind === "url" && (
                            <button
                              className="btn btn-xs"
                              onClick={() => api.openExternalUrl(item.text_content!.trim())}
                            >
                              <ExternalLink size={12} />
                              Open
                            </button>
                          )}
                        </>
                      ) : (
                        <>
                          {(item.available_locally || item.thumbnail_data_uri) && (
                            <button
                              className="btn btn-xs btn-subtle btn-icon"
                              title="Preview"
                              onClick={() => onPreview(item)}
                            >
                              <Eye size={13} />
                            </button>
                          )}
                          {item.available_locally && item.local_path && item.file_count === 1 && (
                            <button
                              className="btn btn-xs btn-subtle btn-icon"
                              title="Upload to bzzhr (share outside Wi-Fi LAN)"
                              onClick={() => onShareBzzhr(item.local_path!)}
                            >
                              <CloudUpload size={13} />
                            </button>
                          )}
                          {!item.available_locally ? (
                            <button
                              className="btn btn-xs btn-lime"
                              onClick={() => api.downloadUniversalItem(item.id).catch((e) => onNotify(`Download failed: ${e}`))}
                            >
                              <Download size={12} />
                              Save
                            </button>
                          ) : (
                            <>
                              <button
                                className="btn btn-xs btn-subtle btn-icon"
                                title="Open Folder"
                                onClick={() =>
                                  api.revealInFolder(item.local_path!).catch((e) => onNotify(`Cannot open folder: ${e}`))
                                }
                              >
                                <FolderOpen size={13} />
                              </button>
                              <button
                                className="btn btn-xs btn-white"
                                onClick={() =>
                                  api.openLocalFile(item.local_path!).catch((e) => onNotify(`Cannot open: ${e}`))
                                }
                              >
                                <ExternalLink size={12} />
                                Open
                              </button>
                            </>
                          )}
                        </>
                      )}
                      <button
                        className="btn btn-xs btn-subtle btn-icon"
                        title="Remove"
                        onClick={() => api.deleteUniversalItem(item.id)}
                      >
                        <Trash2 size={13} />
                      </button>
                    </>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}
