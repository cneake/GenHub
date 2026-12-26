import { useState, useEffect, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { useI18n } from '../i18n';
import type { MenuGroup } from './ToolSidebar';
import './RightSidebar.css';

interface PreviewMsg {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: number;
  files?: Array<{ name: string; kind: 'image' | 'text' | 'binary'; chars?: number; truncated?: boolean }>;
}

interface GlanceMsg {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: number;
  files?: Array<{ name: string; kind: 'image' | 'text' | 'binary' }>;
}

interface RightSidebarProps {
  open: boolean;
  onToggle: () => void;
  tab: 'overview' | 'glance' | 'preview';
  onTabChange: (t: 'overview' | 'glance' | 'preview') => void;
  /* 概览需要按会话自行拉取消息（messages 状态在 ChatMain 内部，App 拿不到） */
  sessionId?: string;
  /* 概述数据 */
  toolName: string;
  toolLogo: ReactNode;
  providerName: string;
  providerConfigured: boolean;
  providerNote?: string;
  sessionTitle: string;
  sessionMessageCount: number;
  sessionUpdatedAt: number;
  sessionPreview: string;
  capabilities: MenuGroup[];
  /* 预览数据 */
  previewMessage: PreviewMsg | null;
}

function fmtTime(ts: number): string {
  if (!ts) return '—';
  try { return new Date(Number(ts) * 1000).toLocaleString('zh-CN'); } catch { return '—'; }
}

export default function RightSidebar(props: RightSidebarProps) {
  const { t } = useI18n();
  const {
    open, onToggle, tab, onTabChange, sessionId,
    toolName, toolLogo, providerName, providerConfigured, providerNote,
    sessionTitle, sessionMessageCount, sessionUpdatedAt, sessionPreview,
    capabilities, previewMessage,
  } = props;

  const [previewMode, setPreviewMode] = useState<'markdown' | 'html'>('markdown');

  /* 概览：切到该 tab 时按 sessionId 自行拉取会话消息 */
  const [glanceMsgs, setGlanceMsgs] = useState<GlanceMsg[] | null>(null);
  const [glanceLoading, setGlanceLoading] = useState(false);
  useEffect(() => {
    if (tab !== 'glance') return;
    if (!sessionId) { setGlanceMsgs(null); return; }
    let alive = true;
    setGlanceLoading(true);
    invoke('get_chat_messages', { sessionId })
      .then(rows => { if (alive) setGlanceMsgs((rows as GlanceMsg[]) || []); })
      .catch(() => { if (alive) setGlanceMsgs([]); })
      .finally(() => { if (alive) setGlanceLoading(false); });
    return () => { alive = false; };
  }, [tab, sessionId, sessionMessageCount]);

  const capCount = capabilities.reduce((n, g) => n + (g.children?.length || 0), 0);
  const content = previewMessage?.content || '';
  const isHtmlDoc = /<!DOCTYPE html/i.test(content) || /<html[\s>]/i.test(content);

  /* 会话摘要（聚合当前上下文，类似助手的概览） */
  const summary = `当前在 ${toolName || '—'} 中，使用 ${providerName || '未配置'} 作为模型提供方`
    + `（${providerConfigured ? '已配置 Key' : '未配置 Key'}）。`
    + `本会话「${sessionTitle || '新对话'}」共 ${sessionMessageCount} 条消息，最近活跃于 ${fmtTime(sessionUpdatedAt)}。`
    + `该工具支持 ${capCount} 项专属能力。`;

  /* 概览统计：从会话消息聚合而来 */
  const gAll = glanceMsgs || [];
  const gUser = gAll.filter(m => m.role === 'user');
  const gAsst = gAll.filter(m => m.role === 'assistant');
  const gCodeBlocks = Math.floor(gAll.reduce((n, m) => n + (String(m.content || '').match(/```/g)?.length || 0), 0) / 2);
  const gAttach = gAll.reduce((n, m) => n + (m.files?.length || 0), 0);
  const gLatestAsst = gAsst.length ? gAsst[gAsst.length - 1] : null;
  const stripMd = (s: string) =>
    String(s || '').replace(/```[\s\S]*?```/g, '[代码]').replace(/[#*`>|-]/g, '').replace(/\s+/g, ' ').trim();

  /* 收起态：右侧细条 */
  if (!open) {
    return (
      <div className="rs-rail" title={t('rightPanel.expand')}>
        <button className="rs-rail-btn" onClick={onToggle} title={t('rightPanel.expand')}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
        </button>
        {/* 收起态只保留展开按钮，不放大 tab 图标，避免占用中间主窗口 */}
      </div>
    );
  }

  return (
    <aside className="rs-panel">
      {/* 头部：Tab + 收起 */}
      <div className="rs-head">
        <div className="rs-tabs">
          <button className={`rs-tab${tab === 'overview' ? ' active' : ''}`} onClick={() => onTabChange('overview')}>{t('rightPanel.overview')}</button>
          <button className={`rs-tab${tab === 'glance' ? ' active' : ''}`} onClick={() => onTabChange('glance')}>{t('rightPanel.glance')}</button>
          <button className={`rs-tab${tab === 'preview' ? ' active' : ''}`} onClick={() => onTabChange('preview')}>{t('rightPanel.preview')}</button>
        </div>
        <button className="rs-collapse" onClick={onToggle} title={t('rightPanel.collapse')}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><polyline points="9 18 15 12 9 6"/></svg>
        </button>
      </div>

      <div className="rs-body">
        {tab === 'overview' ? (
          <div className="rs-overview">
            {/* 当前工具 */}
            <div className="rs-card">
              <div className="rs-card-label">{t('rightPanel.currentTool')}</div>
              <div className="rs-tool-row">
                <span className="rs-tool-logo">{toolLogo}</span>
                <span className="rs-tool-name">{toolName || '—'}</span>
              </div>
            </div>

            {/* 激活 Provider */}
            <div className="rs-card">
              <div className="rs-card-label">{t('rightPanel.provider')}</div>
              <div className="rs-kv">
                <span>{providerName || t('rightPanel.notConfigured')}</span>
                <span className={providerConfigured ? 'rs-dot ok' : 'rs-dot no'}>{providerConfigured ? t('rightPanel.keyOk') : t('rightPanel.keyMissing')}</span>
              </div>
              {providerNote && <div className="rs-note">{providerNote}</div>}
            </div>

            {/* 当前会话 */}
            <div className="rs-card">
              <div className="rs-card-label">{t('rightPanel.session')}</div>
              <div className="rs-kv"><span>{t('rightPanel.sessionTitle')}</span><span className="rs-val">{sessionTitle || '新对话'}</span></div>
              <div className="rs-kv"><span>{t('rightPanel.messages')}</span><span className="rs-val">{sessionMessageCount}</span></div>
              <div className="rs-kv"><span>{t('rightPanel.lastActive')}</span><span className="rs-val">{fmtTime(sessionUpdatedAt)}</span></div>
            </div>

            {/* 会话摘要 */}
            <div className="rs-card rs-summary">
              <div className="rs-card-label">{t('rightPanel.summary')}</div>
              <p className="rs-summary-text">{summary}</p>
            </div>

            {/* 工具能力清单 */}
            <div className="rs-card">
              <div className="rs-card-label">{t('rightPanel.capabilities')}（{capCount}）</div>
              {capabilities.length === 0 ? (
                <div className="rs-empty">{t('rightPanel.noCapabilities')}</div>
              ) : (
                <div className="rs-cap-list">
                  {capabilities.map(g => (
                    <div key={g.id} className="rs-cap-group">
                      <div className="rs-cap-group-title">{g.label}</div>
                      <div className="rs-cap-items">
                        {(g.children || []).map(c => (
                          <div key={c.id} className="rs-cap-item" title={c.desc || c.label}>
                            <span className="rs-cap-name">{c.label}</span>
                            {c.desc && <span className="rs-cap-desc">{c.desc}</span>}
                          </div>
                        ))}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        ) : tab === 'glance' ? (
          <div className="rs-glance">
            {!sessionId ? (
              <div className="rs-empty">{t('rightPanel.noSession')}</div>
            ) : glanceLoading && !glanceMsgs ? (
              <div className="rs-empty">{t('rightPanel.glanceLoading')}</div>
            ) : !gAll.length ? (
              <div className="rs-empty">{t('rightPanel.emptyGlance')}</div>
            ) : (
              <>
                <div className="rs-card">
                  <div className="rs-card-label">{t('rightPanel.turns')}</div>
                  <div className="rs-kv"><span>{t('rightPanel.userTurns')}</span><span className="rs-val">{gUser.length}</span></div>
                  <div className="rs-kv"><span>{t('rightPanel.assistantTurns')}</span><span className="rs-val">{gAsst.length}</span></div>
                  <div className="rs-kv"><span>{t('rightPanel.codeBlocks')}</span><span className="rs-val">{gCodeBlocks}</span></div>
                  <div className="rs-kv"><span>{t('rightPanel.attachments')}</span><span className="rs-val">{gAttach}</span></div>
                </div>

                <div className="rs-card">
                  <div className="rs-card-label">{t('rightPanel.userAsks')}</div>
                  <div className="rs-glance-list">
                    {gUser.slice(-5).reverse().map(m => (
                      <div key={m.id} className="rs-glance-item">
                        <span className="rs-glance-time">{fmtTime(m.timestamp)}</span>
                        <span className="rs-glance-text">{stripMd(m.content).slice(0, 80) || '—'}</span>
                      </div>
                    ))}
                  </div>
                </div>

                {gLatestAsst && (
                  <div className="rs-card">
                    <div className="rs-card-label">{t('rightPanel.latestUpdate')}</div>
                    <p className="rs-summary-text">{stripMd(gLatestAsst.content).slice(0, 260) || '—'}</p>
                  </div>
                )}
              </>
            )}
          </div>
        ) : (
          <div className="rs-preview">
            {!previewMessage ? (
              <div className="rs-empty rs-preview-hint">
                <div style={{ fontSize: 28, marginBottom: 8 }}>👁</div>
                {t('rightPanel.previewHint')}
              </div>
            ) : (
              <>
                <div className="rs-preview-meta">
                  <span className={`rs-role ${previewMessage.role}`}>{previewMessage.role === 'assistant' ? t('rightPanel.assistant') : previewMessage.role === 'user' ? t('rightPanel.user') : t('rightPanel.system')}</span>
                  <span className="rs-time">{fmtTime(previewMessage.timestamp)}</span>
                  {isHtmlDoc && (
                    <div className="rs-mode-switch">
                      <button className={previewMode === 'markdown' ? 'active' : ''} onClick={() => setPreviewMode('markdown')}>{t('rightPanel.markdown')}</button>
                      <button className={previewMode === 'html' ? 'active' : ''} onClick={() => setPreviewMode('html')}>HTML</button>
                    </div>
                  )}
                </div>

                {previewMessage.files && previewMessage.files.length > 0 && (
                  <div className="rs-attachments">
                    {previewMessage.files.map((f, i) => (
                      <div key={i} className="rs-attach">
                        <span className="rs-attach-icon">{f.kind === 'image' ? '🖼' : f.kind === 'text' ? '📄' : '📎'}</span>
                        <span className="rs-attach-name">{f.name}</span>
                        {typeof f.chars === 'number' && <span className="rs-attach-size">{f.chars} 字符</span>}
                        {f.truncated && <span className="rs-attach-trunc">已截断</span>}
                      </div>
                    ))}
                  </div>
                )}

                {isHtmlDoc && previewMode === 'html' ? (
                  <iframe className="rs-html-frame" title="html-preview" srcDoc={content} sandbox="allow-scripts allow-same-origin" />
                ) : (
                  <div className="rs-md">
                    <ReactMarkdown
                      remarkPlugins={[remarkGfm]}
                      components={{
                        code({ className, children, ...rest }: any) {
                          const match = /language-(\w+)/.exec(className || '');
                          return (
                            <pre className="rs-code-block">
                              {match && <div className="rs-code-lang">{match[1]}</div>}
                              <code className={className} {...rest}>{children}</code>
                            </pre>
                          );
                        },
                        a({ href, children, ...rest }: any) {
                          return <a href={href} target="_blank" rel="noreferrer" {...rest}>{children}</a>;
                        },
                        img({ src, alt, ...rest }: any) {
                          return <img className="rs-md-img" src={src} alt={alt} {...rest} />;
                        },
                      }}
                    >{content}</ReactMarkdown>
                  </div>
                )}
              </>
            )}
          </div>
        )}
      </div>
    </aside>
  );
}
