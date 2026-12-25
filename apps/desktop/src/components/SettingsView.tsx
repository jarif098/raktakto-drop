import { useEffect, useState } from "react";
import { FolderOpen, Save, RefreshCw, Trash2, Download } from "lucide-react";
import {
  api,
  type AppSettings,
  type IncomingPolicy,
  type LocalNodeInfo,
  type UpdateCheckResult,
  type UpdateDownloadProgress,
} from "../lib/api";

interface SettingsViewProps {
  settings: AppSettings | null;
  localInfo: LocalNodeInfo | null;
  updateInfo: UpdateCheckResult | null;
  updateDownloading: UpdateDownloadProgress | null;
  onCheckUpdate: () => Promise<void>;
  onInstallUpdate: () => Promise<void>;
  onSettingsSaved: (s: AppSettings) => void;
  onLocalRefreshed: (info: LocalNodeInfo) => void;
  onNotify: (msg: string) => void;
}

export function SettingsView({
  settings,
  localInfo,
  updateInfo,
  updateDownloading,
  onCheckUpdate,
  onInstallUpdate,
  onSettingsSaved,
  onLocalRefreshed,
  onNotify,
}: SettingsViewProps) {
  const [draft, setDraft] = useState<AppSettings | null>(settings);
  const [saving, setSaving] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  if (!draft) return null;

  async function handleSave() {
    if (!draft) return;
    setSaving(true);
    try {
      const saved = await api.updateSettings(draft);
      onSettingsSaved(saved);
      onNotify("Settings saved");
    } catch (e) {
      onNotify(`Save failed: ${e}`);
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <div className="view-header">
        <div>
          <h1 className="view-title">Settings</h1>
          <p className="view-desc">Device, storage, and transfer rules.</p>
        </div>
        <button className="btn btn-red" disabled={saving} onClick={handleSave}>
          <Save size={14} />
          {saving ? "Saving..." : "Save"}
        </button>
      </div>

      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-label">Device Name</div>
            <div className="settings-hint">Shown to other devices on your LAN.</div>
          </div>
          <input
            className="field"
            style={{ maxWidth: 280 }}
            value={draft.device_name}
            onChange={(e) => setDraft({ ...draft, device_name: e.target.value })}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-label">Download Folder</div>
            <div className="settings-hint">Where saved Universal and Private files are stored.</div>
          </div>
          <div style={{ display: "flex", gap: 8, width: 340, maxWidth: "100%" }}>
            <input
              className="field mono"
              value={draft.download_dir}
              onChange={(e) => setDraft({ ...draft, download_dir: e.target.value })}
            />
            <button
              className="btn"
              onClick={async () => {
                const picked = await api.pickFolder();
                if (picked) setDraft({ ...draft, download_dir: picked });
              }}
            >
              <FolderOpen size={14} />
            </button>
          </div>
        </div>
      </div>

      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-label">Incoming Private Transfers</div>
            <div className="settings-hint">Approval behavior for files sent via Private Drop.</div>
          </div>
          <select
            className="select-field"
            style={{ maxWidth: 280 }}
            value={draft.incoming_policy}
            onChange={(e) =>
              setDraft({ ...draft, incoming_policy: e.target.value as IncomingPolicy })
            }
          >
            <option value="always_ask">Always ask</option>
            <option value="auto_accept_trusted">Auto-accept from trusted devices</option>
            <option value="auto_accept_below_threshold">Auto-accept under size limit</option>
            <option value="reject_all">Reject all</option>
          </select>
        </div>

        {draft.incoming_policy === "auto_accept_below_threshold" && (
          <div className="settings-row">
            <div>
              <div className="settings-label">Auto-Accept Limit (MB)</div>
              <div className="settings-hint">Transfers above this size still prompt.</div>
            </div>
            <input
              className="field mono"
              type="number"
              min={1}
              max={102400}
              style={{ maxWidth: 120 }}
              value={draft.auto_accept_threshold_mb}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  auto_accept_threshold_mb: Math.max(1, Number(e.target.value) || 50),
                })
              }
            />
          </div>
        )}

        <div className="settings-row">
          <div>
            <div className="settings-label">mDNS Discovery</div>
            <div className="settings-hint">Advertise and browse _raktakto-drop._udp.local.</div>
          </div>
          <button
            type="button"
            className={`toggle ${draft.enable_mdns ? "on" : ""}`}
            onClick={() => setDraft({ ...draft, enable_mdns: !draft.enable_mdns })}
          />
        </div>

        <div className="settings-row">
          <div>
            <div className="settings-label">UDP LAN Broadcast Fallback</div>
            <div className="settings-hint">Discover peers when multicast is blocked by a router.</div>
          </div>
          <button
            type="button"
            className={`toggle ${draft.enable_udp_beacon ? "on" : ""}`}
            onClick={() => setDraft({ ...draft, enable_udp_beacon: !draft.enable_udp_beacon })}
          />
        </div>
      </div>

      {localInfo && (
        <div className="settings-group">
          <div className="settings-row">
            <div style={{ minWidth: 0 }}>
              <div className="settings-label">Certificate Fingerprint (Ed25519 · BLAKE3)</div>
              <div className="settings-hint mono" style={{ wordBreak: "break-all" }}>
                {localInfo.fingerprint}
              </div>
            </div>
            <button
              className="btn btn-xs"
              onClick={async () => {
                const updated = await api.rotatePin();
                onLocalRefreshed(updated);
                onNotify("Rotated PIN");
              }}
            >
              <RefreshCw size={12} />
              Rotate PIN
            </button>
          </div>

          <div className="settings-row">
            <div>
              <div className="settings-label">Clear Universal Feed</div>
              <div className="settings-hint">Removes synced feed metadata on this device only.</div>
            </div>
            <button
              className="btn btn-xs btn-danger-outline"
              onClick={async () => {
                await api.clearUniversalFeed();
                onNotify("Universal feed cleared");
              }}
            >
              <Trash2 size={12} />
              Clear Feed
            </button>
          </div>
        </div>
      )}

      <div className="settings-group">
        <div className="settings-row">
          <div>
            <div className="settings-label">
              App Updates · v{updateInfo?.current_version ?? "0.2.2"}
            </div>
            <div className="settings-hint">
              {updateDownloading
                ? `Downloading v${updateInfo?.latest_version}… ${updateDownloading.percent.toFixed(0)}%`
                : updateInfo?.update_available
                ? `v${updateInfo.latest_version} is available from GitHub Releases.`
                : "Checks GitHub Releases (jarif098/raktakto-drop) automatically on startup."}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            {updateInfo?.update_available && !updateDownloading && (
              <button className="btn btn-xs btn-red" onClick={onInstallUpdate}>
                <Download size={12} />
                Install v{updateInfo.latest_version}
              </button>
            )}
            <button
              className="btn btn-xs"
              disabled={checkingUpdate || !!updateDownloading}
              onClick={async () => {
                setCheckingUpdate(true);
                try {
                  await onCheckUpdate();
                } finally {
                  setCheckingUpdate(false);
                }
              }}
            >
              <RefreshCw size={12} />
              {checkingUpdate ? "Checking..." : "Check Now"}
            </button>
          </div>
        </div>
      </div>
    </>
  );
}
