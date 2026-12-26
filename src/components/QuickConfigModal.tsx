import { useState, useEffect, useRef, type CSSProperties, type MouseEvent as ReactMouseEvent } from 'react';
import { createPortal } from 'react-dom';
import { invoke } from '@tauri-apps/api/core';

interface Provider {
  id: string;
  name: string;
  base_url: string;
  api_key: string;
  icon: string;
  category: string;
  enabled: boolean;
  sort_order: number;
  api_key_signup_url: string;
  input_price: number | null;
  output_price: number | null;
}

interface QuickConfigModalProps {
  open: boolean;
  toolId: string;
  initialTab?: 'preset' | 'custom';
  onClose: () => void;
  onToast: (msg: string) => void;
}

const OVERLAY_STYLE: CSSProperties = {
  position: 'fixed', inset: 0,
  background: 'rgba(0,0,0,0.65)',
  display: 'flex', alignItems: 'center', justifyContent: 'center',
  zIndex: 9990, backdropFilter: 'blur(4px)',
};
const BOX_STYLE: CSSProperties = {
  minWidth: 520, maxWidth: 640, width: '100%',
  maxHeight: '80vh', overflowY: 'auto', boxSizing: 'border-box',
  boxShadow: '0 16px 48px rgba(0,0,0,0.5)',
};
const CLOSE_STYLE: CSSProperties = {
  background: 'none', border: 'none', color: 'var(--text2, #aaa)',
  fontSize: 18, cursor: 'pointer', padding: '4px 8px', borderRadius: 4,
};
const tabBtnStyle = (active: boolean): CSSProperties => ({
  flex: 1, padding: '8px 12px', borderRadius: 6, fontSize: 13, cursor: 'pointer',
  border: active ? '1px solid var(--accent)' : '1px solid rgba(255,255,255,0.15)',
  background: active ? 'rgba(0,240,255,0.12)' : 'rgba(255,255,255,0.04)',
  color: active ? 'var(--accent)' : 'var(--text, #fff)', fontWeight: active ? 600 : 400,
});

const PRESET_PROVIDERS = [
  { id: 'api-eake-cn', name: 'Token 购买（推荐）', base_url: 'https://api.eake.cn/v1', model: 'gpt-4o-mini', icon: '⚡', category: 'domestic', signup_url: 'https://api.eake.cn' },
  { id: 'volcengine', name: '火山引擎', base_url: 'https://ark.cn-beijing.volces.com/api/v3', model: 'doubao-seed-evolving', icon: '🔥', category: 'domestic' },
  { id: 'siliconflow', name: '硅基流动', base_url: 'https://api.siliconflow.cn/v1', model: 'Qwen/Qwen2.5-7B-Instruct', icon: '💧', category: 'domestic' },
  { id: 'deepseek', name: 'DeepSeek', base_url: 'https://api.deepseek.com/v1', model: 'deepseek-chat', icon: '🔵', category: 'domestic' },
  { id: 'zhipu', name: '智谱 GLM', base_url: 'https://open.bigmodel.cn/api/paas/v4', model: 'glm-4-flash', icon: '🟣', category: 'domestic' },
  { id: 'qwen', name: '通义千问', base_url: 'https://dashscope.aliyuncs.com/compatible-mode/v1', model: 'qwen-plus', icon: '💜', category: 'domestic' },
  { id: 'kimi', name: 'Kimi', base_url: 'https://api.moonshot.cn/v1', model: 'moonshot-v1-8k', icon: '🌙', category: 'domestic' },
  { id: 'openai', name: 'OpenAI', base_url: 'https://api.openai.com/v1', model: 'gpt-4o-mini', icon: '🤖', category: 'overseas' },
  { id: 'anthropic', name: 'Anthropic', base_url: 'https://api.anthropic.com/v1', model: 'claude-3-5-haiku-20241022', icon: '🟤', category: 'overseas' },
];

export default function QuickConfigModal({ open, toolId, initialTab = 'preset', onClose, onToast }: QuickConfigModalProps) {
  const [tab, setTab] = useState<'preset' | 'custom'>(initialTab);
  const [preset, setPreset] = useState<typeof PRESET_PROVIDERS[0] | null>(null);
  const [apiKey, setApiKey] = useState('');
  const [model, setModel] = useState('');
  const [inputPrice, setInputPrice] = useState<string>('');
  const [outputPrice, setOutputPrice] = useState<string>('');
  const [saving, setSaving] = useState(false);
  const [dbProviders, setDbProviders] = useState<Provider[]>([]);

  useEffect(() => {
    if (!open) return;
    invoke('get_providers').then((data: unknown) => setDbProviders(data as Provider[])).catch(() => setDbProviders([]));
  }, [open]);

  const selectPreset = (p: typeof PRESET_PROVIDERS[0]) => {
    setPreset(p);
    setModel(p.model);
    const existing = dbProviders.find(dp => dp.id === p.id);
    setApiKey(existing?.api_key || '');
    setInputPrice(existing?.input_price?.toString() || '');
    setOutputPrice(existing?.output_price?.toString() || '');
    // 如果是 api.eake-cn，弹出指引
    if (p.id === 'api-eake-cn') {
      onToast('点击下方「购买 Token」跳转购买页面');
    }
  };

  const openBuyPage = () => {
    window.open('https://api.eake.cn', '_blank');
  };

  const handleSave = async () => {
    if (!preset || !apiKey.trim()) {
      onToast('请输入 API Key');
      return;
    }
    setSaving(true);
    try {
      await invoke('add_provider', {
        id: preset.id,
        name: preset.name,
        baseUrl: preset.base_url,
        icon: preset.icon,
        category: preset.category,
      });
      await invoke('set_provider_api_key', { providerId: preset.id, apiKey: apiKey.trim() });
      // 保存单价
      const inPrice = inputPrice.trim() ? parseFloat(inputPrice) : null;
      const outPrice = outputPrice.trim() ? parseFloat(outputPrice) : null;
      if (inPrice !== null || outPrice !== null) {
        await invoke('set_provider_pricing', { providerId: preset.id, inputPrice: inPrice, outputPrice: outPrice });
      }
      await invoke('activate_provider_for_tool', { toolId, providerId: preset.id });
      await invoke('set_provider_model', { providerId: preset.id, modelName: model.trim() || preset.model });
      onToast(`已保存 ${preset.name} 配置并激活`);
      setTimeout(() => onToast(''), 5000);
      onClose();
    } catch (e: any) {
      onToast('保存失败: ' + (e?.message || e));
      setTimeout(() => onToast(''), 5000);
    } finally {
      setSaving(false);
    }
  };

  if (!open) return null;

  return createPortal(
    <div style={OVERLAY_STYLE} onClick={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal-box" style={BOX_STYLE} onClick={e => e.stopPropagation()}>
        <div style={{ display:'flex', alignItems:'center', justifyContent:'space-between', marginBottom: 16 }}>
          <span style={{ fontSize: 16, fontWeight: 600, color: 'var(--accent)' }}>⚙ 模型配置</span>
          <button style={CLOSE_STYLE} onClick={onClose}>✕</button>
        </div>

        <div style={{ display:'flex', gap: 8, marginBottom: 16 }}>
          <button style={tabBtnStyle(tab === 'preset')} onClick={() => setTab('preset')}>快速填充预设</button>
          <button style={tabBtnStyle(tab === 'custom')} onClick={() => setTab('custom')}>自定义配置</button>
        </div>

        {tab === 'preset' && (
          <div>
            <div style={{ display:'grid', gridTemplateColumns:'1fr 1fr', gap: 8, marginBottom: 16, maxHeight: 240, overflowY:'auto' }}>
              {PRESET_PROVIDERS.map(p => (
                <div
                  key={p.id}
                  onClick={() => selectPreset(p)}
                  style={{
                    padding: '10px 12px',
                    border: preset?.id === p.id ? '2px solid var(--accent)' : '1px solid rgba(255,255,255,0.1)',
                    borderRadius: 8,
                    cursor: 'pointer',
                    background: preset?.id === p.id ? 'rgba(0,240,255,0.08)' : 'transparent',
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                    fontSize: 13,
                  }}
                >
                  <span style={{ fontSize: 18 }}>{p.icon}</span>
                  <span>{p.name}</span>
                </div>
              ))}
            </div>

            {preset && (
              <div style={{ display:'flex', flexDirection:'column', gap: 10 }}>
                {preset.id === 'api-eake-cn' && (
                  <div style={{ padding: 12, background:'rgba(0,240,255,0.08)', borderRadius: 8, border:'1px solid var(--accent)' }}>
                    <div style={{ fontSize: 13, marginBottom: 8 }}>👋 首次使用？先申请 API Key，再购买 Token</div>
                    <div style={{ display:'flex', gap: 8, marginBottom: 8 }}>
                      <button
                        onClick={() => window.open('https://api.eake.cn', '_blank')}
                        style={{ flex: 1, padding: '10px', background: 'var(--accent)', color: '#000', border: 'none', borderRadius: 6, fontSize: 14, fontWeight: 600, cursor: 'pointer' }}
                      >
                        🔑 申请 API Key
                      </button>
                      <button
                        onClick={openBuyPage}
                        style={{ flex: 1, padding: '10px', background: 'rgba(0,240,255,0.15)', color: 'var(--accent)', border: '1px solid var(--accent)', borderRadius: 6, fontSize: 14, fontWeight: 600, cursor: 'pointer' }}
                      >
                        ⚡ 购买 Token
                      </button>
                    </div>
                    <div style={{ fontSize: 11, color: '#888', marginTop: 4 }}>申请成功后填写 API Key，再购买 Token 即可使用</div>
                  </div>
                )}
                <div style={{ display:'flex', alignItems:'center', gap: 8, padding:'8px 12px', background:'rgba(255,255,255,0.04)', borderRadius: 8, fontSize: 12, color:'#aaa' }}>
                  <span>接口地址：</span>
                  <span style={{ color: '#888', wordBreak:'break-all' }}>{preset.base_url}</span>
                </div>
                <div>
                  <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>API Key *</label>
                  <input
                    type="password"
                    value={apiKey}
                    onChange={e => setApiKey(e.target.value)}
                    placeholder="输入 API Key"
                    style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
                  />
                </div>
                <div>
                  <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>Model（留空使用默认）</label>
                  <input
                    type="text"
                    value={model}
                    onChange={e => setModel(e.target.value)}
                    placeholder={preset.model}
                    style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
                  />
                </div>
                <div style={{ display: 'flex', gap: 8 }}>
                  <div style={{ flex: 1 }}>
                    <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>输入单价（¥/万tokens）</label>
                    <input
                      type="number"
                      step="0.01"
                      value={inputPrice}
                      onChange={e => setInputPrice(e.target.value)}
                      placeholder="留空用默认"
                      style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
                    />
                  </div>
                  <div style={{ flex: 1 }}>
                    <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>输出单价（¥/万tokens）</label>
                    <input
                      type="number"
                      step="0.01"
                      value={outputPrice}
                      onChange={e => setOutputPrice(e.target.value)}
                      placeholder="留空用默认"
                      style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
                    />
                  </div>
                </div>
                <button
                  onClick={handleSave}
                  disabled={saving || !apiKey.trim()}
                  style={{
                    padding: '10px',
                    background: apiKey.trim() ? 'var(--accent)' : 'rgba(255,255,255,0.1)',
                    color: apiKey.trim() ? '#000' : '#666',
                    border: 'none',
                    borderRadius: 8,
                    fontSize: 14,
                    fontWeight: 600,
                    cursor: apiKey.trim() ? 'pointer' : 'not-allowed',
                    marginTop: 4,
                  }}
                >
                  {saving ? '保存中...' : `保存 ${preset.name} 配置`}
                </button>
              </div>
            )}
          </div>
        )}

        {tab === 'custom' && (
          <CustomConfigForm toolId={toolId} onClose={onClose} onToast={onToast} dbProviders={dbProviders} />
        )}
      </div>
    </div>,
    document.body
  );
}

const TRIGGER_STYLE: CSSProperties = {
  width: '100%', padding: '8px 12px',
  background: 'rgba(255,255,255,0.06)',
  border: '1px solid rgba(255,255,255,0.15)',
  borderRadius: 6, color: '#fff', fontSize: 13,
  boxSizing: 'border-box', cursor: 'pointer',
  display: 'flex', alignItems: 'center', gap: 8,
};
const PANEL_BASE: CSSProperties = {
  position: 'fixed', zIndex: 10000,
  background: 'var(--bg, #0a0a0f)', border: '1px solid var(--border, #3a3a5c)',
  borderRadius: 6, maxHeight: 260, overflowY: 'auto',
  boxShadow: '0 8px 24px rgba(0,0,0,0.4)',
};
const itemStyle = (active: boolean, accent = false): CSSProperties => ({
  padding: '8px 12px', cursor: 'pointer', fontSize: 13,
  color: accent ? 'var(--accent, #00f0ff)' : 'var(--text, #e4e4ed)',
  background: active ? 'var(--card-hover, #1e1e32)' : 'transparent',
  whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis',
});
const hoverProps = (active: boolean) => ({
  onMouseEnter: (e: ReactMouseEvent<HTMLDivElement>) => { if (!active) e.currentTarget.style.background = 'var(--card-hover, #1e1e32)'; },
  onMouseLeave: (e: ReactMouseEvent<HTMLDivElement>) => { if (!active) e.currentTarget.style.background = 'transparent'; },
});

/* 与「一键配置 / ModelDropdown」同款的深色自定义下拉，避免原生 select 的系统浅色渲染 */
function ProviderDropdown({ value, providers, onChange }: {
  value: string; providers: Provider[]; onChange: (v: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState({ left: 0, top: 0, width: 0 });
  const triggerRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const h = (e: MouseEvent) => {
      const t = e.target as Node;
      if (triggerRef.current?.contains(t) || panelRef.current?.contains(t)) return;
      setOpen(false);
    };
    document.addEventListener('mousedown', h);
    return () => document.removeEventListener('mousedown', h);
  }, [open]);

  const toggle = () => {
    if (!open && triggerRef.current) {
      const r = triggerRef.current.getBoundingClientRect();
      // 下方空间不足时向上翻，面板始终不超出窗口
      const roomBelow = window.innerHeight - r.bottom;
      const h = Math.min(260, providers.length * 34 + 68);
      setPos({
        left: r.left, width: r.width,
        top: roomBelow < h + 12 ? Math.max(8, r.top - h - 4) : r.bottom + 4,
      });
    }
    setOpen(v => !v);
  };

  const cur = providers.find(p => p.id === value);
  const label = value === '__new__' ? '＋ 新建自定义 Provider'
    : cur ? `${cur.name} (${value})` : '— 选择 Provider —';

  return (
    <div ref={triggerRef} style={{ position: 'relative' }}>
      <div style={TRIGGER_STYLE} onClick={toggle}>
        <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{label}</span>
        <span style={{ color: '#888', fontSize: 10, flexShrink: 0 }}>{open ? '▲' : '▼'}</span>
      </div>
      {open && createPortal(
        <div ref={panelRef} style={{ ...PANEL_BASE, left: pos.left, top: pos.top, width: pos.width }}>
          <div style={itemStyle(value === '')} {...hoverProps(value === '')}
            onClick={() => { onChange(''); setOpen(false); }}>— 选择 Provider —</div>
          {providers.map(p => (
            <div key={p.id} style={itemStyle(value === p.id)} {...hoverProps(value === p.id)}
              onClick={() => { onChange(p.id); setOpen(false); }}>
              {p.name} ({p.id})
            </div>
          ))}
          <div style={{ ...itemStyle(value === '__new__', true), borderTop: '1px solid var(--border, #3a3a5c)' }}
            {...hoverProps(value === '__new__')}
            onClick={() => { onChange('__new__'); setOpen(false); }}>
            ＋ 新建自定义 Provider
          </div>
        </div>, document.body
      )}
    </div>
  );
}

function CustomConfigForm({ toolId, onClose, onToast, dbProviders }: {
  toolId: string;
  onClose: () => void;
  onToast: (msg: string) => void;
  dbProviders: Provider[];
}) {
  const [providerId, setProviderId] = useState('');
  const [newId, setNewId] = useState('');
  const [newName, setNewName] = useState('');
  const [apiKey, setApiKey] = useState('');
  const [baseUrl, setBaseUrl] = useState('');
  const [model, setModel] = useState('');
  const [saving, setSaving] = useState(false);
  const finalId = providerId === '__new__' ? newId.trim() : providerId;
  const canSave = !!finalId && !!apiKey.trim() && !!baseUrl.trim();

  return (
    <div style={{ display:'flex', flexDirection:'column', gap: 12 }}>
      <div>
        <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>选择已有 Provider 或新建</label>
        <ProviderDropdown value={providerId} providers={dbProviders}
          onChange={v => {
            setProviderId(v);
            const p = dbProviders.find(p => p.id === v);
            if (p) { setBaseUrl(p.base_url); setApiKey(p.api_key || ''); }
            else { setBaseUrl(''); setApiKey(''); setModel(''); }
          }} />
      </div>
      {providerId === '__new__' && (
        <div style={{ display:'grid', gridTemplateColumns:'1fr 1fr', gap: 8 }}>
          <div>
            <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>Provider ID *</label>
            <input type="text" value={newId} onChange={e => setNewId(e.target.value)} placeholder="my-provider"
              style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }} />
          </div>
          <div>
            <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>显示名称</label>
            <input type="text" value={newName} onChange={e => setNewName(e.target.value)} placeholder="我的模型"
              style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }} />
          </div>
        </div>
      )}
      <div>
        <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>接口地址</label>
        <input type="text" value={baseUrl} onChange={e => setBaseUrl(e.target.value)} placeholder="https://api.example.com/v1"
          style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
        />
      </div>
      <div>
        <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>API Key *</label>
        <input type="password" value={apiKey} onChange={e => setApiKey(e.target.value)} placeholder="sk-..."
          style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
        />
      </div>
      <div>
        <label style={{ fontSize: 12, color: '#aaa', display:'block', marginBottom: 4 }}>模型</label>
        <input type="text" value={model} onChange={e => setModel(e.target.value)} placeholder="gpt-4o-mini"
          style={{ width: '100%', padding:'8px 12px', background:'rgba(255,255,255,0.06)', border:'1px solid rgba(255,255,255,0.15)', borderRadius: 6, color:'#fff', fontSize: 13, boxSizing:'border-box' }}
        />
      </div>
      <button
        onClick={async () => {
          if (!canSave) { onToast('请填写必填项'); return; }
          setSaving(true);
          try {
            if (providerId === '__new__') {
              await invoke('add_provider', { id: finalId, name: newName.trim() || finalId, baseUrl: baseUrl.trim(), icon: '⚙️', category: 'relay' });
            }
            await invoke('set_provider_api_key', { providerId: finalId, apiKey: apiKey.trim() });
            await invoke('activate_provider_for_tool', { toolId, providerId: finalId });
            if (model.trim()) await invoke('set_provider_model', { providerId: finalId, modelName: model.trim() });
            onToast('自定义配置已保存');
            setTimeout(() => onToast(''), 5000);
            onClose();
          } catch(e: any) { onToast('保存失败: ' + (e?.message || e)); setTimeout(() => onToast(''), 5000); }
          finally { setSaving(false); }
        }}
        disabled={saving || !canSave}
        style={{
          padding: '10px',
          background: canSave ? 'var(--accent)' : 'rgba(255,255,255,0.1)',
          color: canSave ? '#000' : '#666',
          border: 'none',
          borderRadius: 8,
          fontSize: 14,
          fontWeight: 600,
          cursor: canSave ? 'pointer' : 'not-allowed',
        }}
      >
        {saving ? '保存中...' : '保存自定义配置'}
      </button>
    </div>
  );
}
