import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import './CapabilityPanel.css';

interface CapabilityDef {
  key: string;
  label: string;
  category: string;
}

interface HarnessSettings {
  permission_mode: string;
  perm_policy: { read: string; write: string; command: string };
}

const PROFILE_LABELS: Record<string, string> = {
  default: '默认',
  relaxed: '宽松',
  strict: '严格',
};

function getStatus(cap: CapabilityDef, deny: string[], policy: HarnessSettings | null): { label: string; cls: string } {
  if (deny.includes(cap.key)) return { label: '拒绝', cls: 'deny' };
  const catMode = policy?.perm_policy?.[cap.category as 'read' | 'write' | 'command'];
  if (catMode === 'auto') return { label: '允许', cls: 'allow' };
  return { label: '询问', cls: 'ask' };
}

export default function CapabilityPanel({ onClose }: { onClose: () => void }) {
  const [caps, setCaps] = useState<CapabilityDef[]>([]);
  const [deny, setDeny] = useState<string[]>([]);
  const [settings, setSettings] = useState<HarnessSettings | null>(null);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const [c, d, s] = await Promise.all([
        invoke('get_capabilities') as Promise<CapabilityDef[]>,
        invoke('get_capability_deny') as Promise<string[]>,
        invoke('get_harness_settings') as Promise<HarnessSettings>,
      ]);
      setCaps(c);
      setDeny(d);
      setSettings(s);
    } catch (e) {
      console.error(e);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => { load(); }, []);

  const toggleDeny = async (key: string) => {
    const next = deny.includes(key) ? deny.filter(k => k !== key) : [...deny, key];
    await invoke('set_capability_deny', { deny: next });
    setDeny(next);
  };

  const applyProfile = async (profile: string) => {
    const next = await invoke('apply_capability_profile', { profile }) as string[];
    setDeny(next);
  };

  return (
    <div className="capability-panel-root">
      <div className="cp-header">
        <h2 className="cp-title">能力权限</h2>
        <button className="cp-close-btn" onClick={onClose}>✕</button>
      </div>

      <div className="cp-profiles">
        <span className="cp-section-label">快捷策略：</span>
        {['default', 'relaxed', 'strict'].map(p => (
          <button key={p} className="cp-profile-btn" onClick={() => applyProfile(p)}>
            {PROFILE_LABELS[p]}
          </button>
        ))}
      </div>

      <div className="cp-desc">
        下方开关用于「硬拒绝」某类能力；关闭后该能力将按现有 per-category 策略（允许/询问）执行。
      </div>

      {loading ? (
        <div className="cp-empty">加载中...</div>
      ) : (
        <div className="cp-list">
          {caps.map(cap => {
            const status = getStatus(cap, deny, settings);
            return (
              <div key={cap.key} className="cp-item">
                <div className="cp-item-info">
                  <div className="cp-item-label">{cap.label}</div>
                  <div className="cp-item-key">{cap.key}</div>
                </div>
                <div className="cp-item-status">
                  <span className={`cp-status-badge ${status.cls}`}>{status.label}</span>
                  <label className="cp-switch">
                    <input
                      type="checkbox"
                      checked={deny.includes(cap.key)}
                      onChange={() => toggleDeny(cap.key)}
                    />
                    <span>硬拒绝</span>
                  </label>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
