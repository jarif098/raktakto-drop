import { useMemo, useState } from "react";
import {
  ArrowUpRight,
  ArrowDownLeft,
  ShieldCheck,
  ExternalLink,
  FolderOpen,
  RotateCcw,
  Trash2,
  Copy,
  Search,
} from "lucide-react";
import { api, type DropChannel, type HistoryEntry } from "../lib/api";
import { formatBytes, formatRelativeTime, formatSpeed } from "../lib/format";

interface HistoryViewProps {
  entries: HistoryEntry[];
  onRefresh: () => void;
  onNotify: (msg: string) => void;
}

export function HistoryView({ entries, onRefresh, onNotify }: HistoryViewProps) {
  const [channel, setChannel] = useState<"all" | DropChannel>("all");
  const [search, setSearch] = useState("");

  const filtered = useMemo(() => {
    return entries.filter((e) => {
      if (channel !== "all" && e.channel !== channel) return false;
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          e.title.toLowerCase().includes(q) ||
          e.peer_name.toLowerCase().includes(q) ||
          (e.blake3_hash ?? "").toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [entries, channel, search]);

  return (
    <>
      <div className="view-header">
        <div>
          <h1 className="view-title">Transfer History</h1>
          <p className="view-desc">Completed and active transfers.</p>
        </div>
        {entries.length > 0 && (
          <button
            className="btn btn-xs btn-danger-outline"
            onClick={async () => {
              await api.clearHistory();
              onRefresh();
              onNotify("History cleared");
            }}
          >
            <Trash2 size={12} />
            Clear
          </button>
        )}
      </div>

      <div className="control-bar">
        <div className="pill-tabs">
          {(
            [
              ["all", "All"],
              ["universal", "Universal"],
              ["private", "Private"],
            ] as ["all" | DropChannel, string][]
          ).map(([c, label]) => (
            <button
              key={c}
              className={`pill-tab ${channel === c ? "active" : ""}`}
              onClick={() => setChannel(c)}
            >
              <span>{label}</span>
              <span className="pill-tab-num">
                {c === "all" ? entries.length : entries.filter((e) => e.channel === c).length}
              </span>
            </button>
          ))}
        </div>

        <div className="search-wrap">
          <Search size={13} />
          <input
            className="search-input"
            placeholder="Filter transfers..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="quiet-empty">
          <div className="quiet-empty-title">No transfers recorded</div>
          <div className="quiet-empty-sub">Downloads and private sends appear here with speed and BLAKE3 verification.</div>
        </div>
      ) : (
        <table className="ledger-table">
          <thead>
            <tr>
              <th>Item</th>
              <th>Channel</th>
              <th>Device</th>
              <th>Size</th>
              <th>Speed</th>
              <th>Status</th>
              <th>Time</th>
              <th style={{ textAlign: "right" }}>Action</th>
            </tr>
          </thead>
          <tbody>
            {filtered.map((h) => (
              <tr key={h.id}>
                <td>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, maxWidth: 260 }}>
                    {h.direction === "send" ? (
                      <ArrowUpRight size={14} color="#E2F870" style={{ flexShrink: 0 }} />
                    ) : (
                      <ArrowDownLeft size={14} color="#4ADE80" style={{ flexShrink: 0 }} />
                    )}
                    <span className="row-title" style={{ fontSize: 12.5 }}>{h.title}</span>
                  </div>
                </td>
                <td>
                  <span className={`chip ${h.channel === "private" ? "chip-red" : ""}`}>
                    {h.channel}
                  </span>
                </td>
                <td style={{ color: "var(--ink-2)" }}>{h.peer_name}</td>
                <td className="mono" style={{ color: "var(--ink-2)" }}>{formatBytes(h.total_bytes)}</td>
                <td className="mono" style={{ color: "var(--ink-3)" }}>
                  {h.avg_speed_bps > 0 ? formatSpeed(h.avg_speed_bps) : "—"}
                </td>
                <td>
                  <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                    <span
                      className={`chip ${
                        h.status === "completed"
                          ? "chip-ok"
                          : h.status === "failed" || h.status === "declined"
                          ? "chip-red"
                          : "chip-warn"
                      }`}
                    >
                      {h.status}
                    </span>
                    {h.blake3_verified && (
                      <span title={h.blake3_hash ?? "BLAKE3 verified"} style={{ color: "#4ade80", display: "inline-flex" }}>
                        <ShieldCheck size={13} />
                      </span>
                    )}
                  </div>
                </td>
                <td style={{ color: "var(--ink-3)", whiteSpace: "nowrap" }}>
                  {formatRelativeTime(h.created_at)}
                </td>
                <td style={{ textAlign: "right" }}>
                  <div style={{ display: "inline-flex", gap: 5 }}>
                    {h.text_content && (
                      <button
                        className="btn btn-xs"
                        onClick={() => {
                          navigator.clipboard.writeText(h.text_content!);
                          onNotify("Copied");
                        }}
                      >
                        <Copy size={11} />
                      </button>
                    )}
                    {h.local_path && h.status === "completed" && (
                      <>
                        <button
                          className="btn btn-xs btn-subtle btn-icon"
                          title="Open Folder"
                          onClick={() =>
                            api.revealInFolder(h.local_path!).catch((e) => onNotify(`Cannot open folder: ${e}`))
                          }
                        >
                          <FolderOpen size={13} />
                        </button>
                        <button
                          className="btn btn-xs"
                          onClick={() =>
                            api.openLocalFile(h.local_path!).catch((e) => onNotify(`Cannot open: ${e}`))
                          }
                        >
                          <ExternalLink size={11} />
                          Open
                        </button>
                      </>
                    )}
                    {h.channel === "private" &&
                      h.direction === "send" &&
                      (h.status === "failed" || h.status === "cancelled") && (
                        <button
                          className="btn btn-xs"
                          onClick={() => api.retryPrivateTransfer(h.id)}
                        >
                          <RotateCcw size={11} />
                          Retry
                        </button>
                      )}
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}
