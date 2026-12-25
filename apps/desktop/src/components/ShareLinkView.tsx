import { useState } from "react";
import {
  CloudUpload,
  Copy,
  Check,
  ExternalLink,
  Trash2,
  X,
  Radio,
  AlertTriangle,
} from "lucide-react";
import {
  api,
  type BzzhrUploadProgress,
  type BzzhrUploadResult,
} from "../lib/api";
import { formatBytes, formatRelativeTime, formatSpeed } from "../lib/format";

interface ShareLinkViewProps {
  links: BzzhrUploadResult[];
  activeUploads: BzzhrUploadProgress[];
  onStartUpload: (path: string, note?: string, accountId?: string) => void;
  onRemoveLink: (fileId: string) => void;
  onNotify: (msg: string) => void;
}

export function ShareLinkView({
  links,
  activeUploads,
  onStartUpload,
  onRemoveLink,
  onNotify,
}: ShareLinkViewProps) {
  const [note, setNote] = useState("");
  const [accountId, setAccountId] = useState(
    () => localStorage.getItem("raktakto.bzzhr.account") ?? ""
  );
  const [copiedId, setCopiedId] = useState<string | null>(null);

  async function handlePickAndUpload() {
    const paths = await api.pickFiles();
    if (!paths.length) return;
    if (accountId.trim()) {
      localStorage.setItem("raktakto.bzzhr.account", accountId.trim());
    } else {
      localStorage.removeItem("raktakto.bzzhr.account");
    }
    for (const p of paths) {
      onStartUpload(p, note.trim() || undefined, accountId.trim() || undefined);
    }
    setNote("");
  }

  async function handleCopy(item: BzzhrUploadResult) {
    await navigator.clipboard.writeText(item.url);
    setCopiedId(item.file_id);
    onNotify("Copied bzzhr link");
    setTimeout(() => setCopiedId((prev) => (prev === item.file_id ? null : prev)), 1500);
  }

  async function handleShareToLan(item: BzzhrUploadResult) {
    try {
      await api.dropUniversalText(item.url);
      onNotify("Posted link to Universal Drop");
    } catch (e) {
      onNotify(`Failed to post link: ${e}`);
    }
  }

  return (
    <>
      <div className="stage-header">
        <div>
          <h1 className="stage-title">Share Link (bzzhr)</h1>
          <div className="stage-sub">
            Upload files to <span className="mono">w.bzzhr.co</span> to share outside your Wi-Fi LAN.
          </div>
        </div>
        <div className="stage-actions">
          <button className="btn btn-lime" onClick={handlePickAndUpload}>
            <CloudUpload size={14} />
            Upload File
          </button>
        </div>
      </div>

      <div className="float-notice" style={{ flexShrink: 0 }}>
        <AlertTriangle size={14} style={{ flexShrink: 0 }} />
        <span>
          <strong>External upload:</strong> only files you upload here leave your local network. Anyone with the generated <span className="mono">bzzhr.co</span> link can download them.
        </span>
      </div>

      <div className="panel" style={{ display: "flex", flexDirection: "column", gap: 12, flexShrink: 0 }}>
        <div className="panel-heading" style={{ marginBottom: 0 }}>
          <span>Upload Options</span>
          <span className="chip">Anonymous PUT</span>
        </div>

        <div className="split-even">
          <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
            <label style={{ fontSize: 11.5, color: "var(--ink-2)" }}>
              Optional Note (shown under download link, max 500 chars)
            </label>
            <input
              className="field"
              placeholder="e.g. Build v0.2.1 archive"
              value={note}
              maxLength={500}
              onChange={(e) => setNote(e.target.value)}
            />
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
            <label style={{ fontSize: 11.5, color: "var(--ink-2)" }}>
              Optional Account ID (leave blank for anonymous upload)
            </label>
            <input
              className="field mono"
              placeholder="Bearer token / Account ID"
              value={accountId}
              onChange={(e) => setAccountId(e.target.value)}
            />
          </div>
        </div>
      </div>

      {activeUploads.length > 0 && (
        <div className="upload-bar-stack" style={{ flexShrink: 0 }}>
          {activeUploads.map((u) => {
            const pct = Math.max(0, Math.min(100, u.percent));
            const eta =
              u.speed_bps > 0 && u.total > u.uploaded
                ? `${Math.ceil((u.total - u.uploaded) / u.speed_bps)}s left`
                : "";
            return (
              <div key={u.upload_id} className="upload-bar-card">
                <div className="upload-bar-head">
                  <span className="chip chip-lime">BZZHR</span>
                  <span className="upload-bar-title">{u.filename}</span>
                  <span className="mono" style={{ fontSize: 11, color: "var(--ink)" }}>
                    {pct.toFixed(0)}%
                  </span>
                  <button
                    className="btn btn-xs btn-danger-outline btn-icon"
                    title="Cancel upload"
                    onClick={() => api.cancelBzzhr(u.upload_id)}
                  >
                    <X size={12} />
                  </button>
                </div>
                <div className="tx-bar-track upload-bar-track-lg">
                  <div className="tx-bar-fill" style={{ width: `${pct}%` }} />
                </div>
                <div className="tx-bar-meta">
                  <span>
                    {formatBytes(u.uploaded)} / {formatBytes(u.total)}
                  </span>
                  <span>
                    {formatSpeed(u.speed_bps)} {eta}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {links.length === 0 ? (
        <div className="quiet-empty">
          <CloudUpload size={20} strokeWidth={1.6} />
          <div className="quiet-empty-title">No external links yet</div>
          <div className="quiet-empty-sub">
            Click Upload File above, or click the cloud icon on any local item in Universal Drop.
          </div>
        </div>
      ) : (
        <div className="feed-rows">
          {links.map((item) => (
            <div key={item.file_id} className="feed-row">
              <div className="row-thumb" style={{ cursor: "default", color: "var(--lime)" }}>
                <CloudUpload size={17} />
              </div>

              <div className="row-main">
                <div className="row-top">
                  <span className="row-title">{item.filename}</span>
                  <span className="chip chip-lime">bzzhr.co</span>
                  <span className="mono" style={{ fontSize: 11, color: "var(--ink-3)" }}>
                    {formatBytes(item.size)}
                  </span>
                </div>
                <div className="row-meta">
                  <span className="mono" style={{ color: "var(--emerald)" }}>{item.url}</span>
                  <span className="meta-sep">·</span>
                  <span>{formatRelativeTime(item.created_at)}</span>
                  {item.note && (
                    <>
                      <span className="meta-sep">·</span>
                      <span>{item.note}</span>
                    </>
                  )}
                </div>
              </div>

              <div className="row-actions">
                <button className="btn btn-xs btn-lime" onClick={() => handleCopy(item)}>
                  {copiedId === item.file_id ? <Check size={12} /> : <Copy size={12} />}
                  {copiedId === item.file_id ? "Copied" : "Copy"}
                </button>
                <button
                  className="btn btn-xs"
                  title="Send link to LAN feed"
                  onClick={() => handleShareToLan(item)}
                >
                  <Radio size={12} />
                  LAN
                </button>
                <button
                  className="btn btn-xs"
                  onClick={() => api.openExternalUrl(item.url)}
                >
                  <ExternalLink size={12} />
                </button>
                <button
                  className="btn btn-xs btn-subtle btn-icon"
                  title="Remove from list"
                  onClick={() => onRemoveLink(item.file_id)}
                >
                  <Trash2 size={13} />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </>
  );
}
