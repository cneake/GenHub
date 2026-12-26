import { useState, useEffect, useCallback, type CSSProperties } from 'react';
import { invoke } from '@tauri-apps/api/core';

const ALL_TOOLS = [
  'read_file', 'list_dir', 'grep_files', 'find_files', 'web_search', 'web_fetch',
  'memory_search', 'write_file', 'edit_file', 'memory_write', 'run_command', 'delegate_agent',
];

const CATEGORY_LABELS: Record<string, string> = {
  read: '只读工具（读文件/列目录/搜索/联网查询/记忆读取）',
  write: '写工具（写文件/改文件/记忆写入）',
  command: '命令执行（run_command）',
};

function fmtTime(ts: number): string {
  if (!ts) return '';
  const d = new Date(ts * 1000);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

function esc(v: string): string {
  return `"${String(v).replace(/"/g, '""').replace(/\n/g, ' ').replace(/\r/g, '')}"`;
}

export default function HarnessAuditModal({ onClose }: { onClose: () => void }) {
  // 权限策略
  const [permMode, setPermMode] = useState<string>('ask');
  const [policy, setPolicy] = useState<Record<string, string>>({ read: 'auto', write: 'ask', command: 'ask' });
  const [cmdDeny, setCmdDeny] = useState<string>('');
  const [policySaved, setPolicySaved] = useState<string>('');

  // 审计日志
  const [rows, setRows] = useState<any[]>([]);
  const [toolFilter, setToolFilter] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(false);

  const loadSettings = useCallback(async () => {
    try {
      const s: any = await invoke('get_harness_settings');
      if (s) {
        setPermMode(s.permission_mode || 'ask');
        if (s.perm_policy) {
          setPolicy({
            read: s.perm_policy.read || 'auto',
            write: s.perm_policy.write || 'ask',
            command: s.perm_policy.command || 'ask',
          });
        }
        setCmdDeny(s.cmd_deny || '');
      }
    } catch (e) { console.error('[HarnessAudit] loadSettings failed', e); }
  }, []);

  const loadAudit = useCallback(async () => {
    setLoading(true);
    try {
      const data: any[] = await invoke('get_audit_log', {
        limit: 300,
        offset: 0,
        toolFilter: toolFilter || null,
        sessionFilter: null,
      });
      setRows(data || []);
    } catch (e) {
      console.error('[HarnessAudit] get_audit_log failed', e);
      setRows([]);
    } finally {
      setLoading(false);
    }
  }, [toolFilter]);

  useEffect(() => { loadSettings(); loadAudit(); }, [loadSettings, loadAudit]);

  const savePolicy = async () => {
    setPolicySaved('');
    try {
      await invoke('set_harness_settings', {
        permPolicy: JSON.stringify(policy),
        cmdDeny: cmdDeny,
      });
      setPolicySaved('已保存 ✓');
    } catch (e: any) {
      setPolicySaved('保存失败: ' + (e?.message || e));
    }
  };

  const exportCsv = () => {
    if (!rows.length) return;
    const header = ['时间', '会话', '工具', '入参预览', '结果预览'];
    const lines = rows.map((r) => [
      fmtTime(r.created_at),
      r.session_title || r.session_id,
      r.name,
      r.arguments || '',
      r.result_preview || '',
    ].map(esc).join(','));
    const csv = '﻿' + [header.map(esc).join(','), ...lines].join('\n');
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `genhub-audit-${Date.now()}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const cell: CSSProperties = {
    maxWidth: 260, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap',
    fontSize: 12, padding: '6px 8px', borderBottom: '1px solid var(--border)', verticalAlign: 'top',
  };
  const inp: CSSProperties = {
    padding: '7px 9px', borderRadius: 6, border: '1px solid var(--border)',
    background: 'var(--card)', color: 'var(--text)', fontSize: 13,
  };

  return (
    <div className="overlay" onClick={onClose}>
      <div className="modal-box" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 880, maxHeight: '88vh', overflow: 'auto' }}>
        <h3>🛡️ 审计日志 &amp; 权限策略</h3>

        {/* ── 权限白名单 ── */}
        <div style={{ marginTop: 8, padding: 14, borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg3)' }}>
          <div style={{ fontWeight: 600, fontSize: 14, marginBottom: 4 }}>细粒度权限白名单</div>
          <div style={{ fontSize: 12, color: 'var(--text2)', marginBottom: 12 }}>
            当前主模式：<b>{permMode}</b>。下表控制「逐次确认(ask)」模式下各类工具的默认放行策略；主模式为 auto/once 时全部自动放行。
          </div>
          {(['read', 'write', 'command'] as const).map((cat) => (
            <div key={cat} style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 10 }}>
              <div style={{ flex: 1, fontSize: 13 }}>{CATEGORY_LABELS[cat]}</div>
              <select
                value={policy[cat]}
                onChange={(e) => setPolicy((p) => ({ ...p, [cat]: e.target.value }))}
                style={{ ...inp, width: 120 }}
              >
                <option value="auto">自动放行</option>
                <option value="ask">逐次确认</option>
              </select>
            </div>
          ))}
          <div style={{ fontSize: 13, marginBottom: 6 }}>命令禁用名单（叠加在系统高危黑名单之上，逗号/空格/换行分隔）</div>
          <textarea
            value={cmdDeny}
            onChange={(e) => setCmdDeny(e.target.value)}
            placeholder="例如：python -c, curl | sh, wget ..."
            style={{ ...inp, width: '100%', minHeight: 56, resize: 'vertical', fontFamily: 'monospace' }}
          />
          <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginTop: 12 }}>
            <button className="btn" onClick={savePolicy}>保存权限策略</button>
            {policySaved && <span style={{ fontSize: 12, color: policySaved.startsWith('已') ? 'var(--accent)' : '#e5484d' }}>{policySaved}</span>}
          </div>
        </div>

        {/* ── 审计日志 ── */}
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, margin: '18px 0 10px' }}>
          <div style={{ fontWeight: 600, fontSize: 14, flex: 1 }}>工具调用审计日志</div>
          <select value={toolFilter} onChange={(e) => setToolFilter(e.target.value)} style={{ ...inp, width: 160 }}>
            <option value="">全部工具</option>
            {ALL_TOOLS.map((t) => <option key={t} value={t}>{t}</option>)}
          </select>
          <button className="btn" onClick={loadAudit} disabled={loading}>{loading ? '加载中…' : '刷新'}</button>
          <button className="btn" onClick={exportCsv} disabled={!rows.length}>导出 CSV</button>
        </div>

        <div style={{ overflow: 'auto', maxHeight: 360, border: '1px solid var(--border)', borderRadius: 8 }}>
          <table style={{ width: '100%', borderCollapse: 'collapse' }}>
            <thead>
              <tr style={{ position: 'sticky', top: 0, background: 'var(--card)', fontSize: 12 }}>
                <th style={{ ...cell, textAlign: 'left' }}>时间</th>
                <th style={{ ...cell, textAlign: 'left' }}>会话</th>
                <th style={{ ...cell, textAlign: 'left' }}>工具</th>
                <th style={{ ...cell, textAlign: 'left' }}>入参预览</th>
                <th style={{ ...cell, textAlign: 'left' }}>结果预览</th>
              </tr>
            </thead>
            <tbody>
              {rows.length === 0 && (
                <tr><td colSpan={5} style={{ ...cell, textAlign: 'center', color: 'var(--text2)' }}>暂无记录</td></tr>
              )}
              {rows.map((r) => (
                <tr key={r.id}>
                  <td style={cell}>{fmtTime(r.created_at)}</td>
                  <td style={cell} title={r.session_id}>{r.session_title || '(未命名)'}</td>
                  <td style={{ ...cell, fontFamily: 'monospace' }}>{r.name}</td>
                  <td style={cell} title={r.arguments}>{r.arguments || ''}</td>
                  <td style={cell} title={r.result_preview}>{r.result_preview || ''}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div style={{ textAlign: 'right', marginTop: 16 }}>
          <button className="btn" onClick={onClose}>关闭</button>
        </div>
      </div>
    </div>
  );
}
