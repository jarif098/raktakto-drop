import { useEffect, useState } from "react";
import { X, Download, ExternalLink, Copy, FolderOpen } from "lucide-react";
import { api, type UniversalDropItem } from "../lib/api";
import { formatBytes } from "../lib/format";

interface PreviewModalProps {
  item: UniversalDropItem | null;
  onClose: () => void;
  onNotify: (msg: string) => void;
}

export function PreviewModal({ item, onClose, onNotify }: PreviewModalProps) {
  const [textSnippet, setTextSnippet] = useState<string | null>(null);

  useEffect(() => {
    setTextSnippet(null);
    if (!item) return;
    if (
      item.available_locally &&
      item.local_path &&
      (item.kind === "code" || item.kind === "document")
    ) {
      api
        .readTextPreview(item.local_path)
        .then(setTextSnippet)
        .catch(() => setTextSnippet(null));
    }
  }, [item]);

  if (!item) return null;

  const mediaUrl = item.available_locally && item.local_path ? api.filePreviewUrl(item.local_path) : null;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ minWidth: 0 }}>
            <div className="row-title">{item.title}</div>
            <div className="row-meta">
              <span className="mono">{formatBytes(item.total_size)}</span>
              <span className="meta-sep">·</span>
              <span>{item.mime_type}</span>
              <span className="meta-sep">·</span>
              <span>{item.sender_name}</span>
            </div>
          </div>
          <div style={{ display: "flex", gap: 6 }}>
            {item.text_content && (
              <button
                className="btn btn-xs"
                onClick={() => {
                  navigator.clipboard.writeText(item.text_content!);
                  onNotify("Copied");
                }}
              >
                <Copy size={12} />
                Copy
              </button>
            )}
            {!item.available_locally && item.file_count > 0 && (
              <button
                className="btn btn-xs btn-red"
                onClick={() => {
                  api.downloadUniversalItem(item.id);
                  onClose();
                }}
              >
                <Download size={12} />
                Save
              </button>
            )}
            {item.available_locally && item.local_path && (
              <>
                <button className="btn btn-xs" onClick={() => api.openLocalFile(item.local_path!)}>
                  <ExternalLink size={12} />
                  Open
                </button>
                <button className="btn btn-xs" onClick={() => api.revealInFolder(item.local_path!)}>
                  <FolderOpen size={12} />
                </button>
              </>
            )}
            <button className="btn btn-subtle btn-icon" onClick={onClose}>
              <X size={15} />
            </button>
          </div>
        </div>

        <div className="modal-body">
          {(item.kind === "text" || item.kind === "url") && item.text_content ? (
            <pre
              className="mono"
              style={{
                whiteSpace: "pre-wrap",
                wordBreak: "break-word",
                background: "var(--bg-canvas)",
                padding: 14,
                borderRadius: "var(--r-sm)",
                border: "1px solid var(--line-subtle)",
                fontSize: 12.5,
              }}
            >
              {item.text_content}
            </pre>
          ) : item.kind === "image" && (mediaUrl || item.thumbnail_data_uri) ? (
            <div style={{ textAlign: "center" }}>
              <img
                src={mediaUrl ?? item.thumbnail_data_uri!}
                alt={item.title}
                style={{ maxWidth: "100%", maxHeight: "64vh", borderRadius: "var(--r-sm)", objectFit: "contain" }}
              />
              {!mediaUrl && (
                <div style={{ fontSize: 12, color: "var(--ink-3)", marginTop: 10 }}>
                  Thumbnail preview. Save to download full resolution.
                </div>
              )}
            </div>
          ) : item.kind === "video" && mediaUrl ? (
            <video controls src={mediaUrl} style={{ width: "100%", maxHeight: "64vh", borderRadius: "var(--r-sm)", background: "#000" }} />
          ) : item.kind === "audio" && mediaUrl ? (
            <audio controls src={mediaUrl} style={{ width: "100%" }} />
          ) : item.kind === "pdf" && mediaUrl ? (
            <iframe src={mediaUrl} title={item.title} style={{ width: "100%", height: "64vh", border: "none", borderRadius: "var(--r-sm)" }} />
          ) : textSnippet !== null ? (
            <pre
              className="mono"
              style={{
                whiteSpace: "pre-wrap",
                wordBreak: "break-word",
                background: "var(--bg-canvas)",
                padding: 14,
                borderRadius: "var(--r-sm)",
                border: "1px solid var(--line-subtle)",
                fontSize: 12,
              }}
            >
              {textSnippet}
            </pre>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <div style={{ fontSize: 12.5, color: "var(--ink-2)" }}>
                {item.files.length > 1
                  ? `${item.files.length} files (${formatBytes(item.total_size)})`
                  : "Save locally to preview or open this file."}
              </div>
              {item.files.length > 1 && (
                <div
                  className="mono"
                  style={{
                    maxHeight: 280,
                    overflowY: "auto",
                    background: "var(--bg-canvas)",
                    padding: 12,
                    borderRadius: "var(--r-sm)",
                    border: "1px solid var(--line-subtle)",
                    fontSize: 11.5,
                  }}
                >
                  {item.files.slice(0, 200).map((f) => (
                    <div key={f.rel_path} style={{ display: "flex", justifyContent: "space-between", padding: "3px 0" }}>
                      <span>{f.rel_path}</span>
                      <span style={{ color: "var(--ink-3)" }}>{formatBytes(f.size)}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
