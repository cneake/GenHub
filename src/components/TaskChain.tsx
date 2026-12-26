// 任务链可视化（Phase A）：把后端 trace_node 事件绘制成左→右执行图
// 零依赖：纯 SVG + 自写 tidy-tree 布局；工具节点可点开看完整入参/输出。
import React, { useMemo, useState, useRef } from 'react';

export interface TraceNode {
  id: string;
  parent_id: string | null;
  session_id: string;
  role: string; // user | assistant | tool | subagent
  name: string | null;
  input: string | null;
  output: string | null;
  duration_ms: number | null;
  is_sidechain: boolean;
  round: number;
  status: string; // running | ok | denied | error
}

interface Props {
  nodes: TraceNode[];
  sessionId?: string | null;
  onClose?: () => void;
}

const NODE_W = 220;
const NODE_H = 64;
const COL_GAP = 110;
const ROW_GAP = 28;
const PAD_X = 60;
const PAD_Y = 50;

// 角色/状态配色（贴合暗色主题 CSS 变量）
function nodeColor(n: TraceNode): { fill: string; stroke: string; text: string } {
  const deny = n.status === 'denied';
  const err = n.status === 'error';
  if (n.role === 'user') return { fill: 'rgba(0,240,255,0.10)', stroke: '#00f0ff', text: '#aef6ff' };
  if (n.role === 'assistant') {
    if (err) return { fill: 'rgba(248,113,113,0.12)', stroke: '#f87171', text: '#ffc9c9' };
    return { fill: 'rgba(168,85,247,0.12)', stroke: '#a855f7', text: '#e9d5ff' };
  }
  // tool / subagent
  if (deny) return { fill: 'rgba(248,113,113,0.12)', stroke: '#f87171', text: '#ffc9c9' };
  if (err) return { fill: 'rgba(251,146,60,0.12)', stroke: '#fb923c', text: '#ffdcb5' };
  if (n.is_sidechain) return { fill: 'rgba(234,179,8,0.10)', stroke: '#eab308', text: '#fde68a' };
  return { fill: 'rgba(52,211,153,0.10)', stroke: '#34d399', text: '#bbf7d0' };
}

function statusInfo(n: TraceNode): { label: string; dot: string } {
  if (n.status === 'running') return { label: '执行中', dot: '#facc15' };
  if (n.status === 'denied') return { label: '已拒绝', dot: '#f87171' };
  if (n.status === 'error') return { label: '出错', dot: '#fb923c' };
  return { label: '完成', dot: '#34d399' };
}

function truncate(s: string | null, max = 220): string {
  if (!s) return '';
  return s.length > max ? s.slice(0, max) + ' …' : s;
}

export default function TaskChain({ nodes, sessionId, onClose }: Props) {
  const [selected, setSelected] = useState<TraceNode | null>(null);
  const [view, setView] = useState<{ scale: number; tx: number; ty: number }>({ scale: 1, tx: 0, ty: 0 });
  const drag = useRef<{ lastX: number; lastY: number; moved: boolean; active: boolean }>({ lastX: 0, lastY: 0, moved: false, active: false });

  const onWheel = (e: React.WheelEvent) => {
    const factor = e.deltaY > 0 ? 0.9 : 1.1;
    setView((v) => ({ ...v, scale: Math.min(3, Math.max(0.3, v.scale * factor)) }));
  };
  const onDown = (e: React.MouseEvent) => {
    drag.current = { lastX: e.clientX, lastY: e.clientY, moved: false, active: true };
  };
  const onMove = (e: React.MouseEvent) => {
    if (!drag.current.active) return;
    const dx = e.clientX - drag.current.lastX;
    const dy = e.clientY - drag.current.lastY;
    drag.current.lastX = e.clientX;
    drag.current.lastY = e.clientY;
    if (Math.abs(dx) > 2 || Math.abs(dy) > 2) drag.current.moved = true;
    setView((v) => ({ ...v, tx: v.tx + dx, ty: v.ty + dy }));
  };
  const onUp = () => { drag.current.active = false; };

  const layout = useMemo(() => {
    const children: Record<string, TraceNode[]> = {};
    let root: TraceNode | undefined;
    nodes.forEach((n) => {
      if (!n.parent_id) {
        if (!root) root = n;
        return;
      }
      (children[n.parent_id] ||= []).push(n);
    });
    const depth: Record<string, number> = {};
    const assignDepth = (n: TraceNode, d: number) => {
      depth[n.id] = d;
      (children[n.id] || []).forEach((c) => assignDepth(c, d + 1));
    };
    if (root) assignDepth(root, 0);

    const pos: Record<string, { x: number; y: number }> = {};
    let leaf = 0;
    const layoutNode = (n: TraceNode) => {
      const kids = children[n.id] || [];
      if (kids.length === 0) {
        const y = leaf * (NODE_H + ROW_GAP);
        leaf += 1;
        pos[n.id] = { x: (depth[n.id] || 0) * (NODE_W + COL_GAP) + PAD_X, y: y + PAD_Y };
      } else {
        kids.forEach(layoutNode);
        const ys = kids.map((k) => pos[k.id].y);
        const y = (Math.min(...ys) + Math.max(...ys)) / 2;
        pos[n.id] = { x: (depth[n.id] || 0) * (NODE_W + COL_GAP) + PAD_X, y };
      }
    };
    if (root) layoutNode(root);

    let maxDepth = 0;
    Object.values(depth).forEach((d) => (maxDepth = Math.max(maxDepth, d)));
    const width = (maxDepth + 1) * (NODE_W + COL_GAP) + PAD_X * 2;
    const height = Math.max(leaf, 1) * (NODE_H + ROW_GAP) + PAD_Y * 2;
    return { children, pos, root, width, height };
  }, [nodes]);

  const visible = nodes.filter((n) => !sessionId || n.session_id === sessionId);

  if (visible.length === 0) {
    return (
      <div style={panelStyle}>
        <Header onClose={onClose} count={0} />
        <div style={emptyStyle}>🔗 运行一个 Agent 任务后，这里会实时显示「用户 → 各轮 → 工具调用」的执行图。<br />工具节点可点开查看完整入参与输出。</div>
      </div>
    );
  }

  return (
    <div style={panelStyle}>
      <Header onClose={onClose} count={visible.length} />
      <div style={{ display: 'flex', flex: 1, minHeight: 0 }}>
        <div style={{ flex: 1, overflow: 'hidden', background: 'var(--bg, #0c0e14)', position: 'relative' }}>
          <svg
            width="100%"
            height="100%"
            viewBox={`0 0 ${layout.width} ${layout.height}`}
            preserveAspectRatio="xMidYMid meet"
            style={{ display: 'block', position: 'absolute', inset: 0, cursor: drag.current.active ? 'grabbing' : 'grab', touchAction: 'none' }}
            onWheel={onWheel}
            onMouseDown={onDown}
            onMouseMove={onMove}
            onMouseUp={onUp}
            onMouseLeave={onUp}
          >
            <defs>
              <marker id="arrow" markerWidth="10" markerHeight="10" refX="9" refY="3" orient="auto" markerUnits="strokeWidth">
                <path d="M0,0 L0,6 L9,3 z" fill="var(--border, #3a4150)" />
              </marker>
              <filter id="node-shadow" x="-20%" y="-20%" width="140%" height="140%">
                <feDropShadow dx="0" dy="4" stdDeviation="6" floodColor="#000000" floodOpacity="0.35" />
              </filter>
            </defs>
            <g transform={`translate(${view.tx},${view.ty}) scale(${view.scale})`}>
            {/* 连线 */}
            {visible.map((n) => {
              if (!n.parent_id) return null;
              const p = layout.pos[n.id];
              const pp = layout.pos[n.parent_id];
              if (!p || !pp) return null;
              const x1 = pp.x + NODE_W;
              const y1 = pp.y + NODE_H / 2;
              const x2 = p.x - 6;
              const y2 = p.y + NODE_H / 2;
              const mx = (x1 + x2) / 2;
              return (
                <path
                  key={`e-${n.id}`}
                  d={`M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`}
                  fill="none"
                  stroke="var(--border, #3a4150)"
                  strokeWidth={2}
                  markerEnd="url(#arrow)"
                />
              );
            })}
            {/* 节点 */}
            {visible.map((n) => {
              const p = layout.pos[n.id];
              if (!p) return null;
              const c = nodeColor(n);
              const isSel = selected?.id === n.id;
              const label = n.role === 'user' ? '用户' : n.role === 'assistant' ? (n.name || `第 ${n.round} 轮`) : (n.name || (n.role === 'subagent' ? '子Agent' : n.role));
              const st = statusInfo(n);
              const sub = (n.role === 'tool' || n.role === 'subagent') && n.duration_ms != null
                ? `${st.label} · ${n.duration_ms < 10000 ? `${n.duration_ms}ms` : `${(n.duration_ms / 1000).toFixed(1)}s`}`
                : st.label;
              const preview = (n.role === 'tool' || n.role === 'subagent') ? truncate(n.input, 32) : '';
              return (
                <g
                  key={n.id}
                  transform={`translate(${p.x}, ${p.y})`}
                  style={{ cursor: 'pointer' }}
                  onClick={() => { if (!drag.current.moved) setSelected(n); }}
                >
                  <rect
                    width={NODE_W}
                    height={NODE_H}
                    rx={12}
                    fill={c.fill}
                    stroke={isSel ? '#fff' : c.stroke}
                    strokeWidth={isSel ? 2.5 : 1.5}
                    filter="url(#node-shadow)"
                  />
                  <circle cx={14} cy={14} r={4} fill={st.dot} />
                  <text x={14} y={22} fill={c.text} fontSize={13} fontWeight={600}>
                    {truncate(label, 24)}
                  </text>
                  <text x={14} y={40} fill="var(--text-dim, #9aa3b2)" fontSize={11}>
                    {sub}
                  </text>
                  {preview && (
                    <text x={14} y={55} fill="var(--text-dim2, #6b7280)" fontSize={9}>
                      {preview}
                    </text>
                  )}
                </g>
              );
            })}
            </g>
          </svg>
        </div>
        {/* 详情面板 */}
        {selected && (
          <div style={detailStyle}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 8 }}>
              <strong style={{ color: 'var(--text)', fontSize: 13 }}>{selected.name || selected.role}</strong>
              <span style={{ fontSize: 10, color: 'var(--text-dim)' }}>{statusInfo(selected).label}</span>
            </div>
            {selected.round > 0 && (
              <div style={{ fontSize: 11, color: 'var(--text-dim)', marginBottom: 8 }}>第 {selected.round} 轮</div>
            )}
            <div style={labelStyle}>入参 (input)</div>
            <pre style={preStyle}>{selected.input ? selected.input : '（无）'}</pre>
            <div style={labelStyle}>输出 (output)</div>
            <pre style={preStyle}>{selected.output ? selected.output : '（无）'}</pre>
          </div>
        )}
      </div>
    </div>
  );
}

const panelStyle: React.CSSProperties = {
  display: 'flex',
  flexDirection: 'column',
  height: '100%',
  background: 'var(--bg, #0c0e14)',
  color: 'var(--text, #e6e9f0)',
};

const emptyStyle: React.CSSProperties = {
  flex: 1,
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'center',
  textAlign: 'center',
  color: 'var(--text-dim, #8b93a7)',
  fontSize: 14,
  lineHeight: 1.8,
  padding: 40,
};

const detailStyle: React.CSSProperties = {
  width: 360,
  borderLeft: '1px solid var(--border, #2a2f3a)',
  background: 'var(--card, #14171f)',
  padding: 14,
  overflow: 'auto',
  flexShrink: 0,
};

const labelStyle: React.CSSProperties = {
  fontSize: 11,
  color: 'var(--text-dim, #8b93a7)',
  marginTop: 10,
  marginBottom: 4,
  fontWeight: 600,
};

const preStyle: React.CSSProperties = {
  whiteSpace: 'pre-wrap',
  wordBreak: 'break-all',
  fontSize: 11,
  lineHeight: 1.5,
  background: 'var(--bg, #0c0e14)',
  border: '1px solid var(--border, #2a2f3a)',
  borderRadius: 6,
  padding: 8,
  color: 'var(--text, #e6e9f0)',
  maxHeight: 240,
  overflow: 'auto',
  margin: 0,
};

function Header({ onClose, count }: { onClose?: () => void; count: number }) {
  return (
    <div style={headerStyle}>
      <span style={{ fontSize: 14, fontWeight: 600 }}>🔗 任务链</span>
      <span style={{ fontSize: 11, color: 'var(--text-dim, #8b93a7)', marginLeft: 8 }}>{count} 个节点</span>
      <div style={{ flex: 1 }} />
      <button className="panel-close-btn" onClick={onClose} title="返回对话">✕</button>
    </div>
  );
}

const headerStyle: React.CSSProperties = {
  display: 'flex',
  alignItems: 'center',
  padding: '10px 14px',
  borderBottom: '1px solid var(--border, #2a2f3a)',
  background: 'var(--card, #14171f)',
};
