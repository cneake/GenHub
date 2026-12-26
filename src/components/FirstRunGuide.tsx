import React, { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { APP_VERSION } from '../version';

interface FirstRunGuideProps {
  onComplete: () => void;  // 4 步走完或跳过
  onSkipToOldWelcome: () => void;  // 跳到原来的 welcome 阶段（让用户先做工具检测）
}

interface EnvCheck {
  webview2: 'ok' | 'missing' | 'unknown';
  admin: boolean;
  install_path: string;
  disk_free_mb: number;
}

const STORAGE_KEY = 'genhub.first_run.completed';

const FirstRunGuide: React.FC<FirstRunGuideProps> = ({ onComplete, onSkipToOldWelcome }) => {
  const [step, setStep] = useState(0);  // 0..3
  const [env, setEnv] = useState<EnvCheck | null>(null);
  const [envLoading, setEnvLoading] = useState(false);
  const [doNotShowAgain, setDoNotShowAgain] = useState(false);

  useEffect(() => {
    if (step === 1) {
      setEnvLoading(true);
      // 调 Tauri 后端检测环境（如果命令存在）；失败则用前端探测
      (async () => {
        try {
          const res = await invoke<EnvCheck>('check_install_env');
          setEnv(res);
        } catch (_) {
          // 后端命令不存在时降级：用 WebView2 自带判断（navigator.userAgentData）
          setEnv({
            webview2: 'unknown',
            admin: false,
            install_path: '',
            disk_free_mb: 0,
          });
        } finally {
          setEnvLoading(false);
        }
      })();
    }
  }, [step]);

  const handleNext = () => {
    if (step < 3) setStep(step + 1);
    else handleComplete();
  };

  const handlePrev = () => {
    if (step > 0) setStep(step - 1);
  };

  const handleComplete = () => {
    if (doNotShowAgain) {
      try { localStorage.setItem(STORAGE_KEY, '1'); } catch (_) {}
    }
    onComplete();
  };

  const handleOpenInstall = async () => {
    try {
      const { open } = await import('@tauri-apps/plugin-shell');
      await open('https://agent.eake.cn/install/');
    } catch (_) {
      try { window.open('https://agent.eake.cn/install/', '_blank'); } catch (__) {}
    }
  };

  const steps = [
    {
      title: '欢迎使用 GenHub',
      sub: '桌面端 AI 智能体平台 · v' + APP_VERSION,
      icon: '🧠',
    },
    {
      title: '环境检测',
      sub: '检查运行所需的基础组件',
      icon: '🔍',
    },
    {
      title: '重要提示',
      sub: '请花 1 分钟了解关键操作',
      icon: '⚠️',
    },
    {
      title: '准备好了',
      sub: '进入主界面开始使用',
      icon: '🚀',
    },
  ];

  const current = steps[step];

  return (
    <div style={{
      position: 'fixed', inset: 0,
      background: 'radial-gradient(ellipse at top, #0a0a1f 0%, #050510 70%)',
      display: 'flex', alignItems: 'center', justifyContent: 'center',
      zIndex: 9999, padding: 20,
    }}>
      <div style={{
        maxWidth: 560, width: '100%',
        background: 'rgba(13, 19, 36, 0.85)',
        border: '1px solid rgba(45, 66, 97, 0.6)',
        borderRadius: 20,
        padding: '32px 36px',
        boxShadow: '0 20px 60px rgba(0, 0, 0, 0.5)',
        color: '#e4e4ed',
        fontFamily: '-apple-system, BlinkMacSystemFont, "PingFang SC", "Microsoft YaHei", "Segoe UI", sans-serif',
      }}>
        {/* 进度条 */}
        <div style={{ display: 'flex', gap: 6, marginBottom: 24 }}>
          {steps.map((_, i) => (
            <div key={i} style={{
              flex: 1, height: 4, borderRadius: 2,
              background: i <= step ? 'linear-gradient(90deg, #00d4ff, #00f0ff)' : 'rgba(45, 66, 97, 0.5)',
              transition: 'background 0.3s',
            }} />
          ))}
        </div>

        {/* 步骤标题 */}
        <div style={{ textAlign: 'center', marginBottom: 24 }}>
          <div style={{ fontSize: 48, marginBottom: 8 }}>{current.icon}</div>
          <h2 style={{ fontSize: 22, fontWeight: 700, margin: 0, color: '#00f0ff' }}>{current.title}</h2>
          <p style={{ fontSize: 13, color: '#8ba3c7', marginTop: 4 }}>{current.sub}</p>
        </div>

        {/* 步骤内容 */}
        <div style={{ minHeight: 220 }}>
          {step === 0 && (
            <div style={{ fontSize: 14, lineHeight: 1.85, color: '#cbd5e1' }}>
              <p>GenHub 是一个<strong style={{color:'#00f0ff'}}>企业级 AI 智能体平台</strong>，帮你统一管理多家大模型 API，编排 Agent 工作流，调用工具完成复杂任务。</p>
              <ul style={{margin:'14px 0 0 20px',padding:0,color:'#8ba3c7'}}>
                <li>🛠️ 7 款主流 AI CLI 工具一键配置</li>
                <li>🔀 18+ 大模型 Provider 一键切换</li>
                <li>🧩 工具调用 + Agent 工作流编排</li>
                <li>📚 知识库 + 任务链可视化</li>
              </ul>
            </div>
          )}

          {step === 1 && (
            <div style={{ fontSize: 13.5, lineHeight: 1.85 }}>
              {envLoading ? (
                <div style={{ textAlign: 'center', padding: 40, color: '#8ba3c7' }}>
                  <div style={{ fontSize: 32, marginBottom: 8 }}>⏳</div>
                  正在检测运行环境...
                </div>
              ) : env ? (
                <table style={{ width: '100%', borderCollapse: 'collapse' }}>
                  <tbody>
                    <EnvRow label="WebView2 Runtime" status={env.webview2} />
                    <EnvRow label="管理员权限" status={env.admin ? 'ok' : 'info'} />
                    <EnvRow label="安装目录" value={env.install_path} />
                    <EnvRow label="可用磁盘空间" value={env.disk_free_mb > 0 ? `${(env.disk_free_mb/1024).toFixed(1)} GB` : '—'} />
                  </tbody>
                </table>
              ) : (
                <div style={{ color: '#f87171' }}>检测失败，请稍后重试</div>
              )}
              <div style={{ marginTop: 14, padding: 10, background: 'rgba(0, 212, 255, 0.08)', border: '1px solid rgba(0, 212, 255, 0.3)', borderRadius: 8, fontSize: 12, color: '#a7f3d0' }}>
                💡 如果 WebView2 显示 <strong>missing</strong>，需要先装：<a style={{color:'#00d4ff'}} href="https://go.microsoft.com/fwlink/p/?LinkId=2124703" onClick={e=>{e.preventDefault(); handleOpenInstall();}}>微软 WebView2 Evergreen</a>
              </div>
            </div>
          )}

          {step === 2 && (
            <div style={{ fontSize: 13.5, lineHeight: 1.85, color: '#cbd5e1' }}>
              <div style={{ background: 'rgba(255, 181, 71, 0.08)', border: '1px solid rgba(255, 181, 71, 0.3)', borderRadius: 10, padding: 12, marginBottom: 12 }}>
                <b style={{color:'#fde68a'}}>⚠ 第一次启动可能会弹 SmartScreen</b>
                <p style={{margin:'6px 0 0',fontSize:12.5,color:'#fde68a'}}>Windows 对未签名的应用会拦截。遇到时点 <code style={{background:'rgba(255,255,255,0.05)',padding:'1px 4px',borderRadius:3}}>更多信息 → 仍要运行</code> 即可。</p>
              </div>
              <div style={{ background: 'rgba(0, 212, 255, 0.08)', border: '1px solid rgba(0, 212, 255, 0.3)', borderRadius: 10, padding: 12, marginBottom: 12 }}>
                <b style={{color:'#a7f3d0'}}>📖 建议看一遍安装教程</b>
                <p style={{margin:'6px 0 0',fontSize:12.5,color:'#a7f3d0'}}>包含详细 SmartScreen 解锁图文、故障排查 FAQ、免安装版方案。</p>
                <button onClick={handleOpenInstall} style={{
                  marginTop: 8, padding: '6px 14px',
                  background: 'linear-gradient(90deg, #00d4ff, #00f0ff)',
                  border: 0, color: '#001018', borderRadius: 999, cursor: 'pointer',
                  fontSize: 12, fontWeight: 700,
                }}>📖 打开安装教程</button>
              </div>
              <div style={{ background: 'rgba(168, 85, 247, 0.08)', border: '1px solid rgba(168, 85, 247, 0.3)', borderRadius: 10, padding: 12 }}>
                <b style={{color:'#e9d5ff'}}>🔄 后续可在「设置 → 关于」重新打开此引导</b>
              </div>
            </div>
          )}

          {step === 3 && (
            <div style={{ textAlign: 'center', padding: '20px 0' }}>
              <div style={{ fontSize: 56, marginBottom: 12 }}>🎉</div>
              <p style={{ fontSize: 16, color: '#00f0ff', fontWeight: 700, marginBottom: 8 }}>一切就绪</p>
              <p style={{ fontSize: 13, color: '#8ba3c7', lineHeight: 1.7 }}>
                接下来 GenHub 会自动检测你的 7 款 CLI 工具，<br/>
                帮你完成首次配置。
              </p>
            </div>
          )}
        </div>

        {/* 底部操作区 */}
        <div style={{ marginTop: 24, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
          <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12, color: '#8ba3c7', cursor: 'pointer' }}>
            <input type="checkbox" checked={doNotShowAgain} onChange={e => setDoNotShowAgain(e.target.checked)} />
            下次启动不再显示
          </label>
          <div style={{ display: 'flex', gap: 8 }}>
            {step > 0 && (
              <button onClick={handlePrev} style={{
                padding: '8px 16px', background: 'transparent', border: '1px solid rgba(45, 66, 97, 0.6)',
                color: '#cbd5e1', borderRadius: 8, cursor: 'pointer', fontSize: 13, fontFamily: 'inherit',
              }}>上一步</button>
            )}
            {step === 0 && (
              <button onClick={onSkipToOldWelcome} style={{
                padding: '8px 16px', background: 'transparent', border: '1px solid rgba(168, 85, 247, 0.4)',
                color: '#a855f7', borderRadius: 8, cursor: 'pointer', fontSize: 13, fontFamily: 'inherit',
              }}>先做工具检测 →</button>
            )}
            <button onClick={handleNext} style={{
              padding: '8px 22px', background: 'linear-gradient(90deg, #00d4ff, #00f0ff)',
              border: 0, color: '#001018', borderRadius: 8, cursor: 'pointer',
              fontSize: 13, fontWeight: 700, fontFamily: 'inherit',
              boxShadow: '0 0 20px rgba(0, 212, 255, 0.35)',
            }}>{step === 3 ? '开始使用 →' : '下一步 →'}</button>
          </div>
        </div>
      </div>
    </div>
  );
};

// 单行环境检测结果
const EnvRow: React.FC<{ label: string; status?: string; value?: string }> = ({ label, status, value }) => {
  let badge = <span style={{color:'#8ba3c7'}}>—</span>;
  if (status === 'ok') badge = <span style={{color:'#34d399'}}>✅ 正常</span>;
  else if (status === 'missing') badge = <span style={{color:'#f87171'}}>❌ 缺失</span>;
  else if (status === 'info') badge = <span style={{color:'#fbbf24'}}>⚠️ 提示</span>;
  return (
    <tr>
      <td style={{padding:'8px 0',color:'#8ba3c7',fontSize:13}}>{label}</td>
      <td style={{padding:'8px 0',textAlign:'right',fontSize:13,fontFamily:'monospace'}}>{value || badge}</td>
    </tr>
  );
};

export default FirstRunGuide;
