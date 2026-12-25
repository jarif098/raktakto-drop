import { useMemo, useState } from "react";
import {
  FileUp,
  FolderUp,
  ClipboardPaste,
  CornerDownLeft,
  Search,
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
  Trash2,
  ShieldCheck,
  X,
  Plus,
} from "lucide-react";
import {
  api,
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
  items: UniversalDropItem[];
  transfers: TransferProgress[];
  connectedCount: number;
  isDragOver: boolean;
  preparingUpload: string | null;
  onPreparingChange: (label: string | null) => void;
  onPreview: (item: UniversalDropItem) => void;
  onGoDevices: () => void;
  onNotify: (msg: string) => void;
}

type FilterKey = "all" | "files" | "images" | "text" | "folders";

export function UniversalDropView({
  items,
  transfers,
  connectedCount,
  isDragOver,
  preparingUpload,
  onPreparingChange,
  onPreview,
  onGoDevices,
  onNotify,
}: UniversalDropViewProps) {
  const [textInput, setTextInput] = useState("");
  const [filter, setFilter] = useState<FilterKey>("all");
  const [search, setSearch] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const activeByItemId = useMemo(() => {
    const map = new Map<string, TransferProgress>();
    for (const t of transfers) {
      if (t.channel === "universal" && t.item_id && t.status === "transferring") {
        map.set(t.item_id, t);
      }
    }
    return map;
  }, [transfers]);

  const activeUniversalTransfers = useMemo(
    () => transfers.filter((t) => t.channel === "universal" && t.status === "transferring"),
    [transfers]
  );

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
    return items.filter((item) => {
      if (filter === "images" && item.kind !== "image") return false;
      if (filter === "text" && item.kind !== "text" && item.kind !== "url") return false;
      if (filter === "folders" && item.kind !== "folder" && item.kind !== "multi_file") return false;
      if (filter === "files" && (item.kind === "text" || item.kind === "url")) return false;
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          item.title.toLowerCase().includes(q) ||
          item.sender_name.toLowerCase().includes(q) ||
          (item.text_content ?? "").toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [items, filter, search]);

  async function handleSendText() {
    if (!textInput.trim()) return;
    setBusy(true);
    try {
      await api.dropUniversalText(textInput);
      setTextInput("");
      if (connectedCount === 0) {
        onNotify("Dropped locally — open Raktakto Drop on another device on the same Wi-Fi to sync automatically");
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
        onNotify("Dropped locally — open Raktakto Drop on another device on the same Wi-Fi to sync automatically");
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
      // Fall through to binary clipboard items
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

  async function handleDownload(item: UniversalDropItem) {
    try {
      await api.downloadUniversalItem(item.id);
    } catch (e) {
      onNotify(`Download failed: ${e}`);
    }
  }

  async function handleOpen(item: UniversalDropItem) {
    try {
      if (item.kind === "url" && item.text_content) {
        await api.openExternalUrl(item.text_content.trim());
      } else if (item.local_path) {
        await api.openLocalFile(item.local_path);
      }
    } catch (e) {
      onNotify(`Cannot open: ${e}`);
    }
  }

  function renderIcon(kind: UniversalDropItem["kind"]) {
    switch (kind) {
      case "image": return <ImageIcon size={18} />;
      case "video": return <Film size={18} />;
      case "audio": return <Music size={18} />;
      case "folder": return <Folder size={18} />;
      case "archive": return <FileArchive size={18} />;
      case "code": return <FileCode2 size={18} />;
      case "url": return <Link2 size={18} />;
      case "text":
      case "pdf":
      case "document": return <FileText size={18} />;
      default: return <File size={18} />;
    }
  }

  return (
    <>
      <section className={`drop-deck ${isDragOver ? "drag-over" : ""}`}>
        <span className="corner-mark corner-tl" />
        <span className="corner-mark corner-tr" />
        <span className="corner-mark corner-bl" />
        <span className="corner-mark corner-br" />

        <div className="drop-deck-top">
          <div className="drop-hero-copy">
            <div className="drop-eyebrow">
              <span className="drop-eyebrow-bar" />
              <span>Universal Drop</span>
              <span>·</span>
              <span>
                {connectedCount === 0
                  ? "Ready on LAN"
                  : `${connectedCount} ${connectedCount === 1 ? "device" : "devices"} synced`}
              </span>
            </div>
            <h1 className="drop-title">Drop anything. It&apos;s everywhere.</h1>
            <p className="drop-subtitle">
              Drag files or folders into this window, or press <span className="kbd">Ctrl+V</span> to paste.
            </p>
          </div>

          <div className="drop-controls">
            <button className="btn btn-red" onClick={handlePickFiles}>
              <FileUp size={14} />
              Files
            </button>
            <button className="btn" onClick={handlePickFolder}>
              <FolderUp size={14} />
              Folder
            </button>
            <button className="btn" onClick={handlePasteClipboard}>
              <ClipboardPaste size={14} />
              Paste
            </button>
          </div>
        </div>

        <div className="drop-composer">
          <span className="composer-prompt">&gt;</span>
          <input
            className="composer-input"
            placeholder="Drop text, code, or a link..."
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
            className="btn btn-red btn-xs"
            disabled={busy || !textInput.trim()}
            onClick={handleSendText}
          >
            Drop
            <CornerDownLeft size={12} />
          </button>
        </div>
      </section>

      {(preparingUpload || activeUniversalTransfers.length > 0) && (
        <div className="upload-bar-stack">
          {preparingUpload && (
            <div className="upload-bar-card">
              <div className="upload-bar-head">
                <span className="chip chip-red">UPLOADING</span>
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
                  <span className={`chip ${isUpload ? "chip-red" : "chip-ok"}`}>
                    {isUpload ? "UPLOADING" : "DOWNLOADING"}
                  </span>
                  <span className="upload-bar-title">{tx.title}</span>
                  <span className="mono" style={{ fontSize: 11, color: "var(--ink-2)" }}>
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

      <div className="feed-bar">
        <div className="tab-strip">
          {(
            [
              ["all", "All"],
              ["files", "Files"],
              ["images", "Images"],
              ["text", "Text & Links"],
              ["folders", "Folders"],
            ] as [FilterKey, string][]
          ).map(([key, label]) => (
            <button
              key={key}
              className={`tab-btn ${filter === key ? "active" : ""}`}
              onClick={() => setFilter(key)}
            >
              <span>{label}</span>
              <span className="tab-num">{counts[key]}</span>
            </button>
          ))}
        </div>

        <div className="search-wrap">
          <Search size={13} />
          <input
            className="search-input"
            placeholder="Search feed..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="quiet-empty">
          <div className="quiet-empty-title">
            {items.length === 0 ? "Nothing in the feed yet" : "No matching items"}
          </div>
          <div className="quiet-empty-sub">
            {connectedCount === 0
              ? "Open Raktakto Drop on another device on the same Wi-Fi — Universal Drop syncs automatically."
              : "Items dropped from any device on your Wi-Fi appear here automatically."}
          </div>
          {connectedCount === 0 && (
            <button className="btn btn-xs" style={{ marginTop: 6 }} onClick={onGoDevices}>
              <Plus size={13} />
              Pair a Device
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
                            <button className="btn btn-xs" onClick={() => handleOpen(item)}>
                              <ExternalLink size={12} />
                              Open
                            </button>
                          )}
                        </>
                      ) : (
                        <>
                          {(item.available_locally || item.thumbnail_data_uri) && (
                            <button
                              className="btn btn-xs btn-subtle"
                              title="Preview"
                              onClick={() => onPreview(item)}
                            >
                              <Eye size={13} />
                            </button>
                          )}
                          {!item.available_locally ? (
                            <button
                              className="btn btn-xs btn-red"
                              onClick={() => handleDownload(item)}
                            >
                              <Download size={12} />
                              Save
                            </button>
                          ) : (
                            <button className="btn btn-xs" onClick={() => handleOpen(item)}>
                              <ExternalLink size={12} />
                              Open
                            </button>
                          )}
                        </>
                      )}
                      <button
                        className="btn btn-xs btn-subtle"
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
