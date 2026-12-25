import {
  Globe,
  Lock,
  Laptop,
  Clock,
  SlidersHorizontal,
  QrCode,
  RefreshCw,
} from "lucide-react";
import type { LocalNodeInfo } from "../lib/api";
import { BrandMark } from "./Titlebar";

export type NavTab = "universal" | "private" | "devices" | "history" | "settings";

interface SidebarProps {
  active: NavTab;
  onSelect: (tab: NavTab) => void;
  localInfo: LocalNodeInfo | null;
  connectedCount: number;
  pendingOffersCount: number;
  activeTransfersCount: number;
  updateAvailable: boolean;
  onOpenQr: () => void;
  onCheckUpdate: () => void;
}

export function Sidebar({
  active,
  onSelect,
  localInfo,
  connectedCount,
  pendingOffersCount,
  activeTransfersCount,
  updateAvailable,
  onOpenQr,
  onCheckUpdate,
}: SidebarProps) {
  const navItems: {
    id: NavTab;
    label: string;
    icon: JSX.Element;
    badge?: number;
    danger?: boolean;
  }[] = [
    { id: "universal", label: "Universal Drop", icon: <Globe size={17} /> },
    {
      id: "private",
      label: "Private Drop",
      icon: <Lock size={16} />,
      badge: pendingOffersCount > 0 ? pendingOffersCount : undefined,
      danger: true,
    },
    {
      id: "devices",
      label: "Devices",
      icon: <Laptop size={16} />,
      badge: connectedCount > 0 ? connectedCount : undefined,
    },
    {
      id: "history",
      label: "Transfer History",
      icon: <Clock size={16} />,
      badge: activeTransfersCount > 0 ? activeTransfersCount : undefined,
    },
    { id: "settings", label: "Settings", icon: <SlidersHorizontal size={16} /> },
  ];

  return (
    <aside className="icon-rail">
      <div className="rail-top-group">
        <button
          className="rail-brand-btn"
          title="Raktakto Drop"
          onClick={() => onSelect("universal")}
        >
          <BrandMark size={26} />
        </button>

        <nav className="rail-nav-stack">
          {navItems.map((item) => (
            <button
              key={item.id}
              className={`rail-btn ${active === item.id ? "active" : ""}`}
              title={item.label}
              onClick={() => onSelect(item.id)}
            >
              {item.icon}
              {item.badge !== undefined && (
                <span className={`rail-badge ${item.danger ? "danger" : ""}`}>
                  {item.badge}
                </span>
              )}
            </button>
          ))}
        </nav>

        <div className="rail-divider" />

        <div className="rail-nav-stack">
          <button
            className="rail-btn"
            title="Show Pairing QR"
            onClick={onOpenQr}
          >
            <QrCode size={16} />
          </button>
          <button
            className="rail-btn"
            title={updateAvailable ? "Update available" : "Check for updates"}
            onClick={onCheckUpdate}
          >
            <RefreshCw size={15} />
            {updateAvailable && <span className="rail-badge">!</span>}
          </button>
        </div>
      </div>

      <div className="rail-bottom-group">
        <button
          className="rail-status-ring"
          title={
            localInfo
              ? `${localInfo.name} · PIN ${localInfo.pairing_pin}`
              : "Initializing..."
          }
          onClick={onOpenQr}
        >
          <span className={`live-dot ${connectedCount > 0 ? "lime" : "idle"}`} />
        </button>
      </div>
    </aside>
  );
}
