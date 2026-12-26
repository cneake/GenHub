import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import './SessionTimeline.css';

interface SessionItem {
  id: string;
  mtime: number;
}

interface SessionEvent {
  ts: string;
  kind: string;
  data: Record<string, any>;
}

function formatTime(ts: string) {
  try {
    return new Date(ts).toLocaleString('zh-CN');
  } catch {
    return ts;
  }
}

function formatMtime(sec: number) {
  return new Date(sec * 1000).toLocaleString('zh-CN');
}

function eventSummary(kind: string, data: any): string {
  switch (kind) {
    case 'UserMessage':
      return data?.content?.slice(0, 120) || '';
    case 'AgentThought':
      return data?.text?.slice(0, 120) || '';
    case 'ToolCall':
      return `${data?.tool || '?'}(${Object.keys(data?.args || {}).join(', ')})`;
    case 'ToolResult':
      return data?.ok ? '成功' : '失败';
    case 'SubAgentSpawn':
      return `preset=${data?.preset || '?'} budget=${data?.budget || '?'}`;
    case 'Retry':
      return `reason=${data?.reason || '?'} attempt=${data?.attempt || '?'}`;
    case 'LoopDetected':
      return `round=${data?.round || '?'}`;
    case 'TokenBudget':
      return `${data?.used || 0}/${data?.limit || 0}`;
    case 'SessionStart':
      return `model=${data?.model || '?'} profile=${data?.profile || '?'}`;
    case 'SessionEnd':
      return `reason=${data?.reason || '?'}`;
    default:
      return JSON.stringify(data).slice(0, 120);
  }
}

export default function SessionTimeline({ onClose }: { onClose: () => void }) {
  const [sessions, setSessions] = useState<SessionItem[]>([]);
  const [selected, setSelected] = useState<string>('');
  const [events, setEvents] = useState<SessionEvent[]>([]);
  const [loading, setLoading] = useState(false);

  const loadSessions = async () => {
    try {
      const list = await invoke('list_sessions') as [string, number][];
      setSessions(list.map(([id, mtime]) => ({ id, mtime })));
      if (list.length > 0 && !selected) {
        setSelected(list[0][0]);
      }
    } catch (e) {
      console.error('list_sessions failed', e);
    }
  };

  const loadEvents = async (sid: string) => {
    if (!sid) return;
    setLoading(true);
    try {
      const list = await invoke('replay_session_events', { session_id: sid }) as SessionEvent[];
      setEvents(list);
    } catch (e) {
      console.error('replay_session_events failed', e);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadSessions();
  }, []);

  useEffect(() => {
    loadEvents(selected);
  }, [selected]);

  return (
    <div className="session-timeline-root">
      <div className="st-header">
        <h2 className="st-title">会话回放</h2>
        <button className="st-close-btn" onClick={onClose}>✕</button>
      </div>

      <div className="st-toolbar">
        <select
          className="st-select"
          value={selected}
          onChange={e => setSelected(e.target.value)}
        >
          {sessions.length === 0 && <option value="">暂无会话记录</option>}
          {sessions.map(s => (
            <option key={s.id} value={s.id}>
              {s.id} · {formatMtime(s.mtime)}
            </option>
          ))}
        </select>
        <button className="st-btn-refresh" onClick={() => { loadSessions(); loadEvents(selected); }}>
          刷新
        </button>
      </div>

      <div className="st-timeline">
        {loading ? (
          <div className="st-empty">加载中...</div>
        ) : events.length === 0 ? (
          <div className="st-empty">该会话暂无事件记录</div>
        ) : (
          events.map((e, idx) => (
            <div key={idx} className={`st-event st-event-${e.kind}`}>
              <div className="st-event-meta">
                <span className="st-event-kind">{e.kind}</span>
                <span className="st-event-time">{formatTime(e.ts)}</span>
              </div>
              <div className="st-event-summary">{eventSummary(e.kind, e.data)}</div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
