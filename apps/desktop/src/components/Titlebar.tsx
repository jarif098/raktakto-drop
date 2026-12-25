import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Minus,
  Square,
  Copy,
  X,
  Search,
  Bell,
  Radio,
  Layers,
  ShieldCheck,
  Activity,
} from "lucide-react";
import type { LocalNodeInfo } from "../lib/api";

interface TitlebarProps {
  localInfo: LocalNodeInfo | null;
  connectedCount: number;
  totalDevices: number;
  feedCount: number;
  pairedCount: number;
  activeTransfersCount: number;
  alertsCount: number;
  globalSearch: string;
  onSearchChange: (q: string) => void;
  onToggleNotifs: () => void;
  onOpenQr: () => void;
}

export function BrandMark({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 28 28" fill="none" aria-hidden="true">
      <defs>
        <clipPath id="raktakto-lime-clip">
          <path d="M14 2.8C14 2.8 6.2 11.8 6.2 17.4C6.2 21.7 9.69 25.2 14 25.2C18.31 25.2 21.8 21.7 21.8 17.4C21.8 11.8 14 2.8 14 2.8Z" />
        </clipPath>
      </defs>
      <g clipPath="url(#raktakto-lime-clip)">
        <polygon points="3,1 25,1 25,9.5 3,23.5" fill="#E2F870" />
        <polygon points="3,25.5 25,11.5 25,27 3,27" fill="#B8D94B" />
      </g>
    </svg>
  );
}

export function Titlebar({
  localInfo,
  connectedCount,
  totalDevices,
  feedCount,
  pairedCount,
  activeTransfersCount,
  alertsCount,
  globalSearch,
  onSearchChange,
  onToggleNotifs,
  onOpenQr,
}: TitlebarProps) {
  const [maximized, setMaximized] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const appWindow = getCurrentWindow();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  async function handleToggleMax() {
    await appWindow.toggleMaximize();
    setMaximized(await appWindow.isMaximized());
  }

  const initials = (localInfo?.name ?? "RD")
    .split(/[\s\-_]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("") || "RD";

  return (
    <header className="topbar">
      <div className="topbar-drag" data-tauri-drag-region>
        <div className="metric-strip">
          <div className={`metric-chip ${connectedCount > 0 ? "live" : ""}`}>
            <Radio size={12} />
            <span>Online</span>
            <strong>
              {connectedCount}/{Math.max(totalDevices, connectedCount)}
            </strong>
          </div>
          <div className="metric-chip">
            <Layers size={12} />
            <span>Feed</span>
            <strong>{feedCount}</strong>
          </div>
          <div className="metric-chip">
            <ShieldCheck size={12} />
            <span>Paired</span>
            <strong>{pairedCount}</strong>
          </div>
          <div className="metric-chip">
            <Activity size={12} />
            <span>Transfers</span>
            <strong>{activeTransfersCount}</strong>
          </div>
        </div>
      </div>

      <div className="topbar-right">
        <div className="top-search">
          <Search size={13} />
          <input
            ref={searchRef}
            placeholder="Search drops..."
            value={globalSearch}
            onChange={(e) => onSearchChange(e.target.value)}
          />
          <span className="top-search-kbd">Ctrl K</span>
        </div>

        <button
          className="icon-circle-btn"
          title="Notifications & requests"
          onClick={onToggleNotifs}
        >
          <Bell size={14} />
          {alertsCount > 0 && <span className="bell-dot">{alertsCount}</span>}
        </button>

        <button
          className="node-profile-pill"
          title="Show pairing QR & PIN"
          onClick={onOpenQr}
        >
          <span className="node-avatar">{initials}</span>
          <span className="node-profile-meta">
            <span className="node-profile-name">{localInfo?.name ?? "This Device"}</span>
            <span className="node-profile-sub">
              {localInfo ? `${localInfo.local_ips[0] ?? "127.0.0.1"}:${localInfo.port}` : "Starting"}
            </span>
          </span>
        </button>

        <div className="window-controls">
          <button
            className="win-btn"
            title="Minimize"
            onClick={() => appWindow.minimize()}
          >
            <Minus size={13} />
          </button>
          <button
            className="win-btn"
            title={maximized ? "Restore" : "Maximize"}
            onClick={handleToggleMax}
          >
            {maximized ? <Copy size={11} /> : <Square size={11} />}
          </button>
          <button
            className="win-btn close"
            title="Close"
            onClick={() => appWindow.close()}
          >
            <X size={13} />
          </button>
        </div>
      </div>
    </header>
  );
}
