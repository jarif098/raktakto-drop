import { ShieldAlert, Check, X } from "lucide-react";
import { api, type PairingRequestPrompt } from "../lib/api";
import { osDisplayName } from "../lib/format";

interface PairingPromptModalProps {
  prompt: PairingRequestPrompt | null;
  onResolved: (requestId: string) => void;
}

export function PairingPromptModal({ prompt, onResolved }: PairingPromptModalProps) {
  if (!prompt) return null;

  async function decide(accept: boolean) {
    if (!prompt) return;
    await api.respondPair(prompt.request_id, accept);
    onResolved(prompt.request_id);
  }

  return (
    <div className="modal-backdrop">
      <div className="modal-box" style={{ maxWidth: 420 }}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 700, fontSize: 13 }}>
            <ShieldAlert size={15} color="#ef2d36" />
            Pair Request
          </div>
        </div>
        <div className="modal-body" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div>
            <div style={{ fontSize: 15, fontWeight: 700 }}>{prompt.device_name}</div>
            <div style={{ fontSize: 12, color: "var(--ink-2)" }}>
              {osDisplayName(prompt.os)} · {prompt.remote_addr}
            </div>
            <div className="mono" style={{ fontSize: 11, color: "var(--ink-3)", marginTop: 3 }}>
              FP {prompt.short_fingerprint}
            </div>
          </div>

          <div
            style={{
              padding: 14,
              borderRadius: "var(--r-sm)",
              background: "var(--bg-canvas)",
              border: "1px solid var(--red-line)",
              textAlign: "center",
            }}
          >
            <div style={{ fontSize: 10.5, color: "var(--ink-3)", textTransform: "uppercase", letterSpacing: "0.08em" }}>
              Verification Code
            </div>
            <div className="mono" style={{ fontSize: 26, fontWeight: 800, letterSpacing: "0.2em", marginTop: 4 }}>
              {prompt.verification_code}
            </div>
          </div>

          <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
            <button className="btn btn-danger-outline" onClick={() => decide(false)}>
              <X size={13} />
              Deny
            </button>
            <button className="btn btn-red" onClick={() => decide(true)}>
              <Check size={13} />
              Trust
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
