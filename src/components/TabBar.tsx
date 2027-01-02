import { useState, useEffect, useRef } from 'react';
import './TabBar.css';

export interface TabItem {
  id: string;
  sessionId: string;
  title?: string;
  kind?: 'chat' | 'preview';
  url?: string;
}

interface TabBarProps {
  tabs: TabItem[];
  activeTabId: string;
  runningIds?: Record<string, boolean>;
  sessions?: any[];
  onSwitch: (tabId: string) => void;
  onClose: (tabId: string) => void;
  onNew: () => void;
  onRename?: (tabId: string, title: string) => void;
  onSelectSession?: (s: any) => void;
  onBundledSkillsOpen?: () => void;
  onDeleteActive?: () => void;
}

/**
 * 浏览器式标签栏 + 会话操作合并一排：
 * - 每个 tab 关联一个 session，显示 session 标题；运行中显示绿点
 * - 右侧集成「+ 新对话 ▾（含历史话题）」「重命名」「内置技能」「删除」
 * - 双击 tab 或点重命名按钮均可改名；中键 / × 关闭；至少保留一个 tab
 */
export default function TabBar({
  tabs, activeTabId, runningIds, sessions = [],
  onSwitch, onClose, onNew, onRename, onSelectSession, onBundledSkillsOpen, onDeleteActive,
}: TabBarProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingValue, setEditingValue] = useState('');
  const [switchOpen, setSwitchOpen] = useState(false);
  const [scrollEdges, setScrollEdges] = useState({ left: false, right: false });
  const scrollRef = useRef<HTMLDivElement>(null);
  const switchRef = useRef<HTMLDivElement>(null);

  const syncScrollEdges = () => {
    const el = scrollRef.current;
    if (!el) return;
    const left = el.scrollLeft > 2;
    const right = el.scrollLeft + el.clientWidth < el.scrollWidth - 2;
    setScrollEdges(prev => (prev.left === left && prev.right === right ? prev : { left, right }));
  };

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (e.deltaY !== 0 && Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
        e.preventDefault();
        el.scrollLeft += e.deltaY;
      }
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    el.addEventListener('scroll', syncScrollEdges, { passive: true });
    const ro = new ResizeObserver(syncScrollEdges);
    ro.observe(el);
    requestAnimationFrame(syncScrollEdges);
    return () => {
      el.removeEventListener('wheel', onWheel);
      el.removeEventListener('scroll', syncScrollEdges);
      ro.disconnect();
    };
  }, []);

  // 跟随活动标签：新建/切换时自动把当前标签滚入视野（浏览器行为）
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const active = el.querySelector<HTMLElement>('.tab-item.active');
    if (!active) return;
    const left = active.offsetLeft;
    const right = left + active.offsetWidth;
    if (left < el.scrollLeft) el.scrollLeft = Math.max(0, left - 8);
    else if (right > el.scrollLeft + el.clientWidth) el.scrollLeft = right - el.clientWidth + 8;
    requestAnimationFrame(syncScrollEdges);
  }, [activeTabId, tabs.length]);

  const scrollTabs = (dir: -1 | 1) => {
    const el = scrollRef.current;
    if (el) el.scrollBy({ left: dir * Math.max(240, Math.floor(el.clientWidth * 0.7)), behavior: 'smooth' });
  };

  useEffect(() => {
    if (!switchOpen) return;
    const onDoc = (e: MouseEvent) => {
      if (switchRef.current && !switchRef.current.contains(e.target as Node)) setSwitchOpen(false);
    };
    document.addEventListener('mousedown', onDoc);
    return () => document.removeEventListener('mousedown', onDoc);
  }, [switchOpen]);

  const handleClose = (e: React.MouseEvent, tabId: string) => {
    e.stopPropagation();
    if (tabs.length <= 1) return;
    onClose(tabId);
  };

  const handleAuxClick = (e: React.MouseEvent, tabId: string) => {
    if (e.button === 1 && tabs.length > 1) {
      e.preventDefault();
      onClose(tabId);
    }
  };

  const beginRename = (tab: TabItem) => {
    if (!onRename) return;
    setEditingId(tab.id);
    setEditingValue(tab.title || '新对话');
  };

  const commitRename = () => {
    if (editingId && onRename) {
      onRename(editingId, editingValue.trim() || '新对话');
    }
    setEditingId(null);
    setEditingValue('');
  };

  const activeTab = tabs.find(t => t.id === activeTabId);

  return (
    <div className="tab-bar">
      {scrollEdges.left && (
        <button className="tab-scroll-btn left" onClick={() => scrollTabs(-1)} title="向左滚动标签" aria-label="向左滚动标签">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
        </button>
      )}
      <div className="tab-bar-scroll" ref={scrollRef}>
        {tabs.map(tab => {
          const active = tab.id === activeTabId;
          const editing = editingId === tab.id;
          return (
            <div
              key={tab.id}
              className={`tab-item${active ? ' active' : ''}`}
              onClick={() => !editing && onSwitch(tab.id)}
              onAuxClick={(e) => handleAuxClick(e, tab.id)}
              onMouseDown={(e) => { if (e.button === 1) e.preventDefault(); }}
              title={tab.title || '新对话'}
            >
              <span className={`tab-dot${runningIds?.[tab.id] ? ' running' : ''}`} aria-hidden />
              {tab.kind === 'preview' && (
                <svg className="tab-kind-icon" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>
              )}
              {editing ? (
                <input
                  className="tab-title-input"
                  value={editingValue}
                  autoFocus
                  onChange={(e) => setEditingValue(e.target.value)}
                  onBlur={commitRename}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') commitRename();
                    else if (e.key === 'Escape') { setEditingId(null); setEditingValue(''); }
                    e.stopPropagation();
                  }}
                />
              ) : (
                <span className="tab-title" onDoubleClick={() => beginRename(tab)}>
                  {tab.title || '新对话'}
                </span>
              )}
              {tabs.length > 1 && (
                <button
                  className="tab-close"
                  onClick={(e) => handleClose(e, tab.id)}
                  title="关闭标签"
                  aria-label="关闭标签"
                >
                  <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
                </button>
              )}
            </div>
          );
        })}
      </div>
      {scrollEdges.right && (
        <button className="tab-scroll-btn right" onClick={() => scrollTabs(1)} title="向右滚动标签" aria-label="向右滚动标签">
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><polyline points="9 18 15 12 9 6"/></svg>
        </button>
      )}
      <div className="tab-bar-actions">
        <div className="cm-session-switcher" ref={switchRef} style={{ position: 'relative', display: 'inline-block' }}>
          <button className="cm-btn-new" onClick={() => setSwitchOpen(v => !v)} title="新建或切换话题">+ 新对话 ▾</button>
          {switchOpen && (
            <div className="cm-session-dropdown" style={{ position: 'absolute', top: '100%', right: 0, left: 'auto', zIndex: 999, background: '#1e1e1e', border: '1px solid #3c3c3c', borderRadius: 6, minWidth: 220, maxHeight: 300, overflowY: 'auto', marginTop: 4 }}>
              {sessions.length > 0 && sessions.map(s => (
                <div key={s.id} className="cm-session-dropdown-item" style={{ padding: '8px 12px', cursor: 'pointer', color: activeTab?.sessionId === s.id ? '#00f0ff' : '#ccc', fontSize: 13, borderBottom: '1px solid #2a2a2a', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }} onClick={() => { onSelectSession?.(s); setSwitchOpen(false); }} title={s.title || s.id}>
                  {s.title || '无标题'}
                </div>
              ))}
              <div className="cm-session-dropdown-item" style={{ padding: '8px 12px', cursor: 'pointer', color: '#00f0ff', fontSize: 13, fontWeight: 600, borderTop: sessions.length > 0 ? '1px solid #3c3c3c' : 'none' }} onClick={() => { onNew(); setSwitchOpen(false); }}>
                + 新建对话
              </div>
            </div>
          )}
        </div>
        {activeTab && onRename && (
          <button className="cm-btn-header" onClick={() => beginRename(activeTab)} title="重命名当前话题">✏️ 重命名</button>
        )}
        {onBundledSkillsOpen && (
          <button className="cm-btn-header bundled" onClick={onBundledSkillsOpen} title="查看 GenHub 出厂内置技能">📦 内置技能</button>
        )}
        {onDeleteActive && (
          <button className="cm-btn-header danger" onClick={onDeleteActive} title="删除当前话题">🗑️ 删除</button>
        )}
        <button className="tab-new" onClick={onNew} title="新建标签 (Ctrl+T)">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>
        </button>
      </div>
    </div>
  );
}
