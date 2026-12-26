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
  onSwitch: (tabId: string) => void;
  onClose: (tabId: string) => void;
  onNew: () => void;
  onRename?: (tabId: string, title: string) => void;
}

/**
 * 浏览器式标签栏：
 * - 每个 tab 关联一个 session，显示 session 标题（无标题时显示"新对话"）
 * - 中键 / × 关闭；至少保留一个 tab
 * - 滚轮横滚 + 拖拽改顺序（可选，先不实现拖拽，避免范围扩大）
 * - 双击 tab 标题可重命名（可选，依赖 onRename 回调，未传则禁用）
 */
export default function TabBar({ tabs, activeTabId, onSwitch, onClose, onNew, onRename }: TabBarProps) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingValue, setEditingValue] = useState('');
  const scrollRef = useRef<HTMLDivElement>(null);

  // 滚轮横滚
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
    return () => el.removeEventListener('wheel', onWheel);
  }, []);

  const handleClose = (e: React.MouseEvent, tabId: string) => {
    e.stopPropagation();
    if (tabs.length <= 1) return;
    onClose(tabId);
  };

  const handleAuxClick = (e: React.MouseEvent, tabId: string) => {
    // 中键关闭
    if (e.button === 1 && tabs.length > 1) {
      e.preventDefault();
      onClose(tabId);
    }
  };

  const handleDoubleClick = (tab: TabItem) => {
    if (!onRename) return;
    setEditingId(tab.id);
    setEditingValue(tab.title || '新对话');
  };

  const commitRename = () => {
    if (editingId && onRename) {
      const v = editingValue.trim() || '新对话';
      onRename(editingId, v);
    }
    setEditingId(null);
    setEditingValue('');
  };

  return (
    <div className="tab-bar">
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
              onMouseDown={(e) => {
                if (e.button === 1) e.preventDefault();
              }}
              title={tab.title || '新对话'}
            >
              <span className="tab-dot" aria-hidden />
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
                <span
                  className="tab-title"
                  onDoubleClick={() => handleDoubleClick(tab)}
                >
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
      <button className="tab-new" onClick={onNew} title="新建标签 (Ctrl+T)">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>
      </button>
    </div>
  );
}