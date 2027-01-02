import { useMemo, useState, useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import freeData from '../data/free-llm-apis.json';
import './FreeQuotaPanel.css';

interface FreeModel {
  id: string | null;
  name?: string | null;
  context?: string;
  maxOutput?: string;
  modality?: string;
  rateLimit?: string;
}

interface FreeProvider {
  name: string;
  category: string;
  country?: string;
  flag?: string;
  url: string;
  baseUrl: string;
  description: string;
  footnoteRef?: string | null;
  models: FreeModel[];
}

interface Props {
  providers: Array<{ id: string; name: string; base_url?: string; api_key?: string | null }>;
  freePriority: boolean;
  onPriorityChange: (enabled: boolean) => Promise<void>;
  onClose: () => void;
  onImported: () => void;
  onToast?: (msg: string, type?: 'success' | 'error') => void;
}

type PresetKey = 'all' | 'fast' | 'models' | 'frontier' | 'nokey' | 'eu';

const PRESETS: Array<{ key: PresetKey; label: string; hint: string; words: string[] }> = [
  { key: 'all', label: '全部', hint: '23 家永久免费厂商', words: [] },
  { key: 'fast', label: '最快推理', hint: 'Groq / Cerebras 等 LPU 低延迟', words: ['groq', 'cerebras', 'fireworks', 'sambanova'] },
  { key: 'models', label: '模型最多', hint: 'NVIDIA NIM / Cloudflare / Hugging Face', words: ['nvidia', 'cloudflare', 'hugging face', 'huggingface'] },
  { key: 'frontier', label: '免费前沿开源', hint: 'OpenRouter :free / Kilo / NVIDIA', words: ['openrouter', 'kilo', 'nvidia', 'chutes'] },
  { key: 'nokey', label: '免注册免 Key', hint: 'OVHcloud / Kilo Code / LLM7.io', words: ['ovhcloud', 'kilo', 'llm7', 'no key', 'no signup', 'anonymous'] },
  { key: 'eu', label: '欧盟托管', hint: 'OVHcloud / LLM7.io / Hugging Face', words: ['ovhcloud', 'llm7', 'hugging face', 'huggingface', 'european', 'france', 'uk'] },
];

const NO_KEY_TOKEN = 'no-key';

const NO_KEY_WORDS = ['ovhcloud', 'kilo', 'llm7', 'no key', 'no api key', 'no signup', 'anonymous', 'no account'];

function isNoKeyVendor(p: FreeProvider): boolean {
  return NO_KEY_WORDS.some(w => [p.name, p.description, p.baseUrl].join(' ').toLowerCase().includes(w));
}

const AGENT_PROMPT = '帮我从内置免费 API 清单里挑一个最适合当前任务的永久免费 Provider，给出官方领取入口、免费限额、OpenAI 兼容 Base URL，并说明怎么在 GenHub 里配置。';

function slugOf(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
}

function providerIdOf(name: string): string {
  return `free-${slugOf(name) || 'provider'}`;
}

export default function FreeQuotaPanel({ providers, freePriority, onPriorityChange, onClose, onImported, onToast }: Props) {
  const allProviders = useMemo(() => (freeData.providers as FreeProvider[]) || [], []);
  const [tab, setTab] = useState<'quota' | 'skill'>('quota');
  const [preset, setPreset] = useState<PresetKey>('all');
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<'all' | 'provider_api' | 'inference_provider'>('all');
  const [expanded, setExpanded] = useState<string | null>(null);
  const [keyDraft, setKeyDraft] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [imported, setImported] = useState<Record<string, boolean>>({});
  const [checking, setChecking] = useState(false);
  const [switching, setSwitching] = useState(false);
  const autoAddedRef = useRef(false);

  const existingIds = useMemo(() => new Set(providers.map(p => p.id)), [providers]);
  const existingUrls = useMemo(
    () => new Set(providers.map(p => (p.base_url || '').trim().replace(/\/+$/, ''))),
    [providers]
  );

  const filtered = useMemo(() => {
    const p = PRESETS.find(x => x.key === preset)!;
    const q = query.trim().toLowerCase();
    return allProviders.filter(item => {
      if (category !== 'all' && item.category !== category) return false;
      const blob = [item.name, item.description, item.country || '', item.baseUrl,
        ...(item.models || []).map(m => `${m.id || m.name || ''} ${m.rateLimit || ''}`)].join(' ').toLowerCase();
      if (p.words.length && !p.words.some(w => blob.includes(w))) return false;
      if (q && !blob.includes(q)) return false;
      return true;
    });
  }, [allProviders, preset, query, category]);

  const isImported = (p: FreeProvider) =>
    imported[p.name] || existingIds.has(providerIdOf(p.name)) ||
    existingUrls.has((p.baseUrl || '').trim().replace(/\/+$/, ''));

  const handleImport = async (p: FreeProvider) => {
    const id = providerIdOf(p.name);
    const key = (keyDraft[p.name] || '').trim();
    setBusy(p.name);
    try {
      await invoke('add_provider', {
        id,
        name: p.name,
        baseUrl: p.baseUrl,
        icon: p.flag || '🆓',
        category: 'overseas',
      });
      const nokey = !key && isNoKeyVendor(p);
      const effectiveKey = key || (nokey ? NO_KEY_TOKEN : '');
      if (effectiveKey) {
        await invoke('set_provider_api_key', { providerId: id, apiKey: effectiveKey });
      }
      if (p.models?.[0]?.id) {
        await invoke('set_provider_model', { providerId: id, modelName: p.models[0].id });
      }
      setImported(prev => ({ ...prev, [p.name]: true }));
      onToast?.(`已导入 ${p.name}${nokey ? '（免 Key 自动直连）' : key ? ' 并保存 API Key' : ''}，可在「一键配置」中选用`, 'success');
      onImported();
    } catch (e: any) {
      onToast?.(`导入失败: ${e?.message || e}`, 'error');
    } finally {
      setBusy(null);
    }
  };

  // 补齐旧版本已导入但未写入占位令牌的免 Key Provider
  useEffect(() => {
    (async () => {
      let n = 0;
      for (const pv of providers) {
        if (!pv.id.startsWith('free-') || pv.api_key) continue;
        const src = allProviders.find(x => providerIdOf(x.name) === pv.id);
        if (src && isNoKeyVendor(src)) {
          try {
            await invoke('set_provider_api_key', { providerId: pv.id, apiKey: NO_KEY_TOKEN });
            n++;
          } catch { /* 忽略单个失败 */ }
        }
      }
      if (n > 0) onImported();
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleCheck = async () => {
    setChecking(true);
    try {
      const r = await invoke<{
        checked: number;
        alive: string[];
        removed: Array<{ name: string; reason: string }>;
      }>('check_free_providers');
      const msg = r.removed.length
        ? `检测 ${r.checked} 家：可用 ${r.alive.length}，已自动删除失效 ${r.removed.length} 家（${r.removed.map(x => x.name).join('、')}）`
        : `检测 ${r.checked} 家：全部可用（${r.alive.length}）`;
      onToast?.(msg, r.removed.length ? 'error' : 'success');
      onImported();
    } catch (e: any) {
      onToast?.(`检测失败: ${e?.message || e}`, 'error');
    } finally {
      setChecking(false);
    }
  };

  const handleToggle = async (enabled: boolean) => {
    setSwitching(true);
    try {
      await onPriorityChange(enabled);
      onImported();
    } finally {
      setSwitching(false);
    }
  };

  const copyPrompt = async () => {
    try {
      await navigator.clipboard.writeText(AGENT_PROMPT);
      onToast?.('已复制智能体提问，可粘贴到对话', 'success');
    } catch {
      onToast?.('复制失败，请手动选中文本复制', 'error');
    }
  };

  return (
    <div className="overlay fq-overlay" onClick={onClose}>
      <div className="fq-modal" onClick={e => e.stopPropagation()}>
        <div className="fq-head">
          <div>
            <h3>免费额度 · 一键导入</h3>
            <p>永久免费 LLM API 清单 · 数据源 CC0-1.0（mnfst/awesome-free-llm-apis）· 更新于 {freeData.lastUpdated}</p>
          </div>
          <button className="fq-close" onClick={onClose} aria-label="关闭">✕</button>
        </div>

        <div className="fq-tabs">
          <button className={tab === 'quota' ? 'active' : ''} onClick={() => setTab('quota')}>免费 Provider（{allProviders.length}）</button>
          <button className={tab === 'skill' ? 'active' : ''} onClick={() => setTab('skill')}>智能体技能</button>
        </div>

        {tab === 'quota' ? (
          <>
            <div className="fq-presets">
              {PRESETS.map(x => (
                <button key={x.key} className={`fq-preset${preset === x.key ? ' active' : ''}`} onClick={() => setPreset(x.key)} title={x.hint}>
                  {x.label}
                </button>
              ))}
            </div>

            <div className="fq-toolbar">
              <input className="fq-search" value={query} onChange={e => setQuery(e.target.value)} placeholder="搜索厂商、模型、限额（如 gemini / groq / 1000 RPM）" />
              <select className="fq-select" value={category} onChange={e => setCategory(e.target.value as typeof category)}>
                <option value="all">全部类型</option>
                <option value="provider_api">官方 API</option>
                <option value="inference_provider">推理服务商</option>
              </select>
            </div>

            <div className="fq-switch-row">
              <label className="fq-switch-label">
                <input type="checkbox" className="fq-switch" checked={freePriority}
                  disabled={switching} onChange={e => handleToggle(e.target.checked)} />
                <span>免费额度优先</span>
                <small>开启后优先启用免费 Provider 并暂停一键配置；免费全失效自动回退自有 Key</small>
              </label>
              <button className="fq-check-btn" disabled={checking} onClick={handleCheck}>
                {checking ? '检测中…' : '🔍 检测失效'}
              </button>
            </div>

            <div className="fq-notice">
              仅导入官方 Base URL 与模型配置，不代领、不共享 API Key。需申请 Key 的厂商请点右侧超链到官网领取；免 Key 通道已自动接入。限额与条款以官方文档为准。
            </div>

            <div className="fq-list">
              {filtered.length === 0 && <div className="fq-empty">没有匹配的免费 Provider，换个关键词试试。</div>}
              {filtered.map(p => {
                const done = isImported(p);
                const open = expanded === p.name;
                const noKey = /no key|no api key|no signup|anonymous|no account/i.test(p.description || '');
                return (
                  <div className="fq-card" key={p.name}>
                    <div className="fq-card-top">
                      <div className="fq-title">
                        <span className="fq-flag">{p.flag || '🌐'}</span>
                        <strong>{p.name}</strong>
                        <span className="fq-tag">{p.category === 'provider_api' ? '官方 API' : '推理服务'}</span>
                        {noKey && <span className="fq-tag fq-tag-free">免 Key</span>}
                        <span className="fq-count">{p.models?.length || 0} 模型</span>
                      </div>
                      <div className="fq-actions">
                        <a className="fq-link" href={p.url} target="_blank" rel="noreferrer">{noKey ? '免 Key 入口 ↗' : '申请 API Key ↗'}</a>
                        <button className={`fq-import${done ? ' done' : ''}`} disabled={done || busy === p.name} onClick={() => handleImport(p)}>
                          {done ? '已导入' : busy === p.name ? '导入中…' : '一键导入'}
                        </button>
                      </div>
                    </div>
                    <div className="fq-desc">{p.description}</div>
                    <div className="fq-url">{p.baseUrl}</div>
                    <div className="fq-card-foot">
                      <button className="fq-expand" onClick={() => setExpanded(open ? null : p.name)}>
                        {open ? '收起模型 ▲' : `查看模型与限额 ▼`}
                      </button>
                      {!done && <span className="fq-keyhint">导入时可顺手粘贴已领取的 API Key</span>}
                    </div>
                    {open && (
                      <div className="fq-models">
                        {(p.models || []).map((m, i) => (
                          <div className="fq-model" key={m.id || m.name || i}>
                            <code>{m.id || m.name || '—'}</code>
                            <span>{m.context || '-'} 上下文</span>
                            <span>{m.rateLimit || '限额见官网'}</span>
                          </div>
                        ))}
                        {!done && (
                          <div className="fq-keyrow">
                            <input
                              type="password"
                              value={keyDraft[p.name] || ''}
                              onChange={e => setKeyDraft(prev => ({ ...prev, [p.name]: e.target.value }))}
                              placeholder="可选：粘贴你在官网领取的 API Key（本地加密保存）"
                            />
                            <button className="fq-import" disabled={busy === p.name} onClick={() => handleImport(p)}>导入并保存 Key</button>
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </>
        ) : (
          <div className="fq-skill">
            <h4>内置技能：free-llm-apis（CC0-1.0）</h4>
            <p>已随 GenHub 内置 <code>skills/free-llm-apis/SKILL.md</code> 与两份厂商配置参考，供智能体在对话中回答「哪个免费 API 能用、限额多少、怎么配置」。</p>
            <ul>
              <li>按需求推荐：最快推理 / 模型最多 / 免费前沿开源 / 欧盟托管 / 免注册免 Key</li>
              <li>覆盖 {allProviders.length} 家永久免费厂商、{allProviders.reduce((n, p) => n + (p.models?.length || 0), 0)} 个模型，附官方领取入口、限额与 OpenAI 兼容 Base URL</li>
              <li>隐私提醒：部分免费通道不适合发送敏感提示词，详见技能参考文档</li>
            </ul>
            <div className="fq-prompt-box">
              <div className="fq-prompt-label">推荐在对话中这样问智能体</div>
              <pre>{AGENT_PROMPT}</pre>
              <button className="fq-import" onClick={copyPrompt}>复制提问</button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
