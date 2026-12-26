import { useState, useEffect, useRef } from 'react';

/* ── 模型下拉组件（支持可用性 emoji+颜色）── */
export default function ModelDropdown({
  value, options, onChange, isApiKeyLike, getModelInfo, loading, onRefresh, providerId
}: {
  value: string; options: {id:string; name?:string; function_calling:boolean|null}[];
  onChange: (id:string)=>void; isApiKeyLike: (s:string|null|undefined)=>boolean;
  getModelInfo: (id:string)=>{label:string;emoji:string;available:boolean};
  loading: boolean; onRefresh: ()=>void; providerId: string;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const h = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false); };
    document.addEventListener('mousedown', h);
    return () => document.removeEventListener('mousedown', h);
  }, [open]);

  const sel = options.find(o => o.id === value);
  const info = sel ? getModelInfo(sel.id) : null;

  const list = options.filter(o => !isApiKeyLike(o.id));

  return (
    <div style={{display:'flex',gap:6,alignItems:'center',position:'relative',flex:1}}>
      <div ref={ref} style={{flex:1,position:'relative'}} onClick={() => setOpen(v => !v)}>
        <div style={{
          ...({fontSize:12,padding:'6px 10px',background:'var(--bg)',border:'1px solid var(--border)',
              borderRadius:6,color:info && !info.available ? 'var(--text3)' : 'var(--text)',
              cursor:'pointer',display:'flex',alignItems:'center',gap:6,overflow:'hidden'}),
        }}>
          <span style={{fontSize:13,flexShrink:0,
            color: !info ? '#888' : !info.available ? '#888' : info.emoji==='✅'?'#4ade80':'#facc15'
          }}>{info?.emoji || ''}</span>
          <span style={{flex:1,overflow:'hidden',textOverflow:'ellipsis',whiteSpace:'nowrap',
            color:info && !info.available ? 'var(--text3)' : undefined
          }}>
            {sel ? ((sel.name||sel.id) + (info?.label ? ` (${info.label})` : '')) : '-- 选择模型 --'}
          </span>
          <span style={{color:'var(--text3)',fontSize:10,flexShrink:0}}>{open?'▲':'▼'}</span>
        </div>
        {open && (
          <div style={{
            position:'absolute',top:'100%',left:0,right:0,zIndex:9999,
            background:'var(--bg)',border:'1px solid var(--border)',borderRadius:6,
            maxHeight:280,overflowY:'auto',marginTop:4,
            boxShadow:'0 8px 24px rgba(0,0,0,0.4)',
          }}>
            {list.length===0 && <div style={{padding:'12px 14px',color:'var(--text3)',fontSize:12}}>暂无模型，请先点「刷新」</div>}
            {list.map(opt => {
              const i = getModelInfo(opt.id);
              const isSel = opt.id === value;
              return (
                <div key={opt.id}
                  onClick={() => { onChange(opt.id); setOpen(false); }}
                  style={{
                    padding:'7px 14px',cursor:'pointer',fontSize:12,
                    display:'flex',alignItems:'center',gap:6,
                    color: i.available ? 'var(--text)' : 'var(--text3)',
                    background: isSel ? 'var(--card-hover)' : 'transparent',
                    textDecoration: i.available ? 'none' : 'line-through',
                  }}
                  onMouseEnter={e => { if(!isSel) (e.target as HTMLDivElement).style.background='var(--card-hover)'; }}
                  onMouseLeave={e => { if(!isSel) (e.target as HTMLDivElement).style.background='transparent'; }}
                >
                  <span style={{fontSize:13,flexShrink:0,
                    color: !i.available?'#888':i.emoji==='✅'?'#4ade80':'#facc15'
                  }}>{i.emoji}</span>
                  <span style={{flex:1,overflow:'hidden',textOverflow:'ellipsis',whiteSpace:'nowrap',
                    color:i.available?undefined:'var(--text3)'
                  }}>
                    {opt.name||opt.id}{i.label&&opt.name?` (${i.label})`:''}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>
      <button style={{fontSize:11,padding:'4px 8px',background:'var(--card)',border:'1px solid var(--border)',borderRadius:4,color:'var(--accent)',cursor:'pointer',flexShrink:0}}
        onClick={e => { e.stopPropagation(); onRefresh(); }}
        disabled={loading}
      >
        {loading?'加载中':'刷新'}
      </button>
    </div>
  );
}
