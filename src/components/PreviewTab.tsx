import { useState, useEffect } from 'react';
import './PreviewTab.css';

interface PreviewTabProps {
  url: string;
  onUrlChange: (url: string) => void;
}

/**
 * 预览标签：地址栏 + iframe，内嵌渲染本地起的服务 / 生成的网页。
 * 不加载 Tauri 子窗口，直接复用主 WebView2，成本极低。
 * URL 跟随标签（存在父组件的 tab.url），切走切回不丢。
 */
export default function PreviewTab({ url, onUrlChange }: PreviewTabProps) {
  const [input, setInput] = useState(url);
  const [nav, setNav] = useState(url);
  // 外部 url 变化（切回该标签）时同步输入框
  useEffect(() => { setInput(url); }, [url]);

  const go = () => {
    let u = input.trim();
    if (!u) return;
    if (!/^https?:\/\//i.test(u)) u = 'http://' + u;
    setNav(u);
    onUrlChange(u);
  };

  const reload = () => {
    // 追加无意义 query 强制刷新（绕过可能的缓存）
    const sep = nav.includes('?') ? '&' : '?';
    setNav(nav + sep + '_r=' + Date.now());
  };

  return (
    <div className="preview-tab">
      <div className="preview-bar">
        <button className="preview-btn" onClick={reload} title="刷新">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/></svg>
        </button>
        <input
          className="preview-input"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Enter') go(); }}
          placeholder="http://localhost:5173"
          spellCheck={false}
        />
        <button className="preview-go" onClick={go}>前往</button>
      </div>
      <iframe className="preview-iframe" src={nav} title="预览" />
    </div>
  );
}
