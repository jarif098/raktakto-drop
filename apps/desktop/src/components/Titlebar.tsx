import { useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, Copy, X } from "lucide-react";
import type { LocalNodeInfo } from "../lib/api";

interface TitlebarProps {
  localInfo: LocalNodeInfo | null;
  connectedCount: number;
}

export function BrandMark({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <defs>
        <clipPath id="raktakto-drop-clip">
          <path d="M12 3.8C12 3.8 6.8 10.2 6.8 14.2C6.8 17.1 9.13 19.4 12 19.4C14.87 19.4 17.2 17.1 17.2 14.2C17.2 10.2 12 3.8 12 3.8Z" />
        </clipPath>
      </defs>
      <rect x="1" y="1" width="22" height="22" rx="5" fill="#101012" stroke="#28282E" strokeWidth="1" />
      <g clipPath="url(#raktakto-drop-clip)">
        <polygon points="5,3 19,3 19,8.4 5,18.8" fill="#DC1E28" />
        <polygon points="5,20.5 19,10.1 19,21 5,21" fill="#B6151E" />
      </g>
    </svg>
  );
}

export function Titlebar({ localInfo, connectedCount }: TitlebarProps) {
  const [maximized, setMaximized] = useState(false);
  const appWindow = getCurrentWindow();

  async function handleToggleMax() {
    await appWindow.toggleMaximize();
    setMaximized(await appWindow.isMaximized());
  }

  return (
    <header className="titlebar">
      <div className="titlebar-drag" data-tauri-drag-region>
        <div className="titlebar-brand" data-tauri-drag-region>
          <BrandMark size={18} />
          <span data-tauri-drag-region>Raktakto Drop</span>
        </div>

        <span className="titlebar-divider" />

        <div className="titlebar-status" data-tauri-drag-region>
          <span className={`live-dot ${connectedCount === 0 ? "idle" : ""}`} />
          <span data-tauri-drag-region>
            {localInfo ? `${localInfo.local_ips[0] ?? "127.0.0.1"}:${localInfo.port}` : "Starting..."}
          </span>
          <span style={{ color: "var(--ink-4)" }}>/</span>
          <span data-tauri-drag-region>
            {connectedCount === 0
              ? "No peers online"
              : `${connectedCount} ${connectedCount === 1 ? "device" : "devices"} online`}
          </span>
        </div>
      </div>

      <div className="window-controls">
        <button
          className="win-btn"
          title="Minimize"
          onClick={() => appWindow.minimize()}
        >
          <Minus size={14} />
        </button>
        <button
          className="win-btn"
          title={maximized ? "Restore" : "Maximize"}
          onClick={handleToggleMax}
        >
          {maximized ? <Copy size={12} /> : <Square size={12} />}
        </button>
        <button
          className="win-btn close"
          title="Close"
          onClick={() => appWindow.close()}
        >
          <X size={14} />
        </button>
      </div>
    </header>
  );
}
