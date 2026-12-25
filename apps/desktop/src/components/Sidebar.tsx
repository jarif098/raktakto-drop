import {
  Globe,
  Lock,
  Laptop,
  Clock,
  SlidersHorizontal,
  QrCode,
} from "lucide-react";
import type { LocalNodeInfo } from "../lib/api";

export type NavTab = "universal" | "private" | "devices" | "history" | "settings";

interface SidebarProps {
  active: NavTab;
  onSelect: (tab: NavTab) => void;
  localInfo: LocalNodeInfo | null;
  connectedCount: number;
  pendingOffersCount: number;
  activeTransfersCount: number;
  onOpenQr: () => void;
}

export function Sidebar({
  active,
  onSelect,
  localInfo,
  connectedCount,
  pendingOffersCount,
  activeTransfersCount,
  onOpenQr,
}: SidebarProps) {
  const primaryNav: { id: NavTab; label: string; icon: JSX.Element; count?: number; alert?: boolean }[] = [
    { id: "universal", label: "Universal Drop", icon: <Globe size={15} /> },
    {
      id: "private",
      label: "Private Drop",
      icon: <Lock size={15} />,
      count: pendingOffersCount > 0 ? pendingOffersCount : undefined,
      alert: pendingOffersCount > 0,
    },
    {
      id: "devices",
      label: "Devices",
      icon: <Laptop size={15} />,
      count: connectedCount > 0 ? connectedCount : undefined,
    },
    {
      id: "history",
      label: "Transfer History",
      icon: <Clock size={15} />,
      count: activeTransfersCount > 0 ? activeTransfersCount : undefined,
      alert: activeTransfersCount > 0,
    },
    { id: "settings", label: "Settings", icon: <SlidersHorizontal size={15} /> },
  ];

  return (
    <aside className="rail">
      <div>
        <div className="nav-section-label">Workspace</div>
        <nav className="nav-stack">
          {primaryNav.map((item) => (
            <button
              key={item.id}
              className={`nav-item ${active === item.id ? "active" : ""}`}
              onClick={() => onSelect(item.id)}
            >
              {item.icon}
              <span>{item.label}</span>
              {item.count !== undefined && (
                <span className={`nav-count ${item.alert ? "alert" : ""}`}>
                  {item.count}
                </span>
              )}
            </button>
          ))}
        </nav>
      </div>

      <div className="node-dock">
        <div className="node-dock-card">
          <div className="node-dock-top">
            <div style={{ display: "flex", alignItems: "center", gap: 7, minWidth: 0 }}>
              <span className="live-dot" />
              <span className="node-name">{localInfo?.name ?? "This Device"}</span>
            </div>
            <button
              className="btn btn-subtle btn-icon"
              title="Show Pairing QR"
              onClick={onOpenQr}
            >
              <QrCode size={14} />
            </button>
          </div>
          <div className="node-endpoint">
            {localInfo?.local_ips?.[0] ?? "127.0.0.1"}:{localInfo?.port ?? 47821}
          </div>
          {localInfo && (
            <div className="node-pin-row">
              <span>PIN</span>
              <span className="node-pin-val">{localInfo.pairing_pin}</span>
            </div>
          )}
        </div>
      </div>
    </aside>
  );
}
