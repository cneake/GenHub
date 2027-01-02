import React, { useState, useEffect, useCallback, useRef, Suspense, lazy } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { save } from '@tauri-apps/plugin-dialog';
import { writeTextFile } from '@tauri-apps/plugin-fs';
import { check as checkForUpdate, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { createPortal } from 'react-dom';
import donateWechatImg from './assets/donate-wechat.jpg';
import donateAlipayImg from './assets/donate-alipay.jpg';
import ModelDropdown from './components/ModelDropdown';
import QuickConfigModal from './components/QuickConfigModal';
import ErrorBoundary from './components/ErrorBoundary';
import Terminal from './components/Terminal';
import TerminalManager from './components/TerminalManager';
import BundledSkillsPanel from './components/BundledSkillsPanel';
import FreeQuotaPanel from './components/FreeQuotaPanel';
import ChatSidebar from './components/ChatSidebar';
import ChatMain from './components/ChatMain';
import PreviewTab from './components/PreviewTab';
import AgentChatView from './components/AgentChatView';
import TabBar from './components/TabBar';
import type { TabItem } from './components/TabBar';
import MemoryPanel from './components/MemoryPanel';
import SandboxPanel from './components/SandboxPanel';
import CronPanel from './components/CronPanel';
import TaskChain from './components/TaskChain';
import type { TraceNode } from './components/TaskChain';
import RiskNoticeModal from './components/RiskNoticeModal';
import HarnessAuditModal from './components/HarnessAuditModal';
import SkillOverlay from './components/SkillOverlay';
import FirstRunGuide from './components/FirstRunGuide';
import RightSidebar from './components/RightSidebar';
import { TOOL_MENUS } from './components/ToolSidebar';
// React.lazy: 懒加载重组件（减少首屏 bundle 大小）
const SkillsPanel = lazy(() => import('./components/SkillsPanel'));
const AgentManager = lazy(() => import('./components/AgentManager'));
const OrchestratorPanel = lazy(() => import('./components/OrchestratorPanel'));
const SessionTimeline = lazy(() => import('./components/SessionTimeline'));
const CapabilityPanel = lazy(() => import('./components/CapabilityPanel'));
import { MISSING_TOOLS_CONFIG, TOOL_LOGOS, PROVIDER_LOGOS, PROVIDER_BRAND, MCP_PRESETS, compareVersions } from './constants';
import type { Provider, CliTool, ModelCapability, ToolDetectResult } from './types';
import { I18nProvider, useI18n } from './i18n';
import { APP_VERSION, APP_VERSION_BUILD_DATE } from './version';
import './App.css';

function App() {
  // 子窗口模式：仅渲染技能调用浮窗（独立可拖出窗口），不加载主界面
  const isOverlayWindow = new URLSearchParams(window.location.search).get('window') === 'skill-overlay';
  if (isOverlayWindow) {
    return <SkillOverlay onClose={() => { getCurrentWindow().close().catch(() => {}); }} />;
  }
  const { t } = useI18n();
  const [phase, setPhase] = useState<'splash' | 'first_run' | 'welcome' | 'detecting' | 'main'>('splash');
  const [splashProgress, setSplashProgress] = useState(0);

  /* ── Splash 进度条动画 + 加载提示 ── */
  const splashTips = [
    t('splash.tip1'),
    t('splash.tip2'),
    t('splash.tip3'),
    t('splash.tip4'),
    t('splash.tip5'),
  ];
  const [splashTip, setSplashTip] = useState(0);
  const [splashDone, setSplashDone] = useState(false); // splash 动画完成
  const [dataReady, setDataReady] = useState(false);  // 数据加载完成
  const [pendingPhase, setPendingPhase] = useState<'splash' | 'first_run' | 'welcome' | 'main'>('main'); // 数据就绪后要去的阶段

  // 强制设置 body 背景色，防止白屏
  useEffect(() => {
    document.body.style.background = '#0a0a0f';
    document.documentElement.style.background = '#0a0a0f';
  }, []);

  /* ── 自动更新：启动 8 秒后静默检查（避开启动网络高峰），有新版弹横幅 ── */
  const [upd, setUpd] = useState<Update | null>(null);
  const [updBusy, setUpdBusy] = useState(false);
  const [updDismissed, setUpdDismissed] = useState(false);
  useEffect(() => {
    let alive = true;
    const timer = setTimeout(() => {
      checkForUpdate()
        .then(u => { if (alive && u?.available) setUpd(u); })
        .catch(e => console.warn('[updater] 检查更新失败（离线或服务器未配置）:', e));
    }, 8000);
    return () => { alive = false; clearTimeout(timer); };
  }, []);

  const installUpdate = async () => {
    if (!upd || updBusy) return;
    setUpdBusy(true);
    try {
      await upd.downloadAndInstall();
      await relaunch();
    } catch (e) {
      console.error('[updater] 更新安装失败:', e);
      setUpdBusy(false);
    }
  };

  useEffect(() => {
    if (phase === 'splash') {
      const duration = 7000; // 7秒
      // 进度条：匀速推进
      const interval = setInterval(() => {
        setSplashProgress(prev => {
          if (prev >= 100) { clearInterval(interval); return 100; }
          return prev + Math.ceil(100 / (duration / 50));
        });
      }, 50);
      // 提示文字轮播
      const tipInterval = setInterval(() => {
        setSplashTip(prev => (prev + 1) % splashTips.length);
      }, 700);
      const timer = setTimeout(() => {
        clearInterval(interval);
        clearInterval(tipInterval);
        setSplashDone(true); // 标记 splash 动画完成
      }, duration);
      return () => { clearInterval(interval); clearInterval(tipInterval); clearTimeout(timer); };
    } else {
      setSplashProgress(0);
    }
  }, [phase]);

  // splash 动画完成 + 数据就绪 → 切换阶段
  useEffect(() => {
    if (splashDone && dataReady) {
      setPhase(pendingPhase);
    }
  }, [splashDone, dataReady, pendingPhase]);
  const [detectResults, setDetectResults] = useState<ToolDetectResult[]>([]);
  const [tools, setTools] = useState<CliTool[]>([]);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [activeTool, setActiveTool] = useState(() => {
    // 从 localStorage 读取上次选择的工具，默认 claude-code
    try {
      const saved = localStorage.getItem('genhub-active-tool');
      return saved || 'claude-code';
    } catch {
      return 'claude-code';
    }
  });
  const [installed, setInstalled] = useState<string[]>([]);
  const [detectProgress, setDetectProgress] = useState<{ current: number; total: number; toolName: string }>({ current: 0, total: 6, toolName: '' });
  const [detectDone, setDetectDone] = useState(false);
  const [installingTool, setInstallingTool] = useState<string | null>(null);
  // DEBUG: phase/activeTool 跟踪
  useEffect(() => {
    const saved = (() => { try { return localStorage.getItem('genhub-active-tool'); } catch { return null; } })();
    console.log('[GenHub DEBUG] phase=', phase, 'activeTool=', activeTool, 'localStorage=', saved);
  }, [phase, activeTool]);
  const [addOpen, setAddOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [aboutTab, setAboutTab] = useState<'project' | 'disclaimer'>('project');
  const [riskNoticeOpen, setRiskNoticeOpen] = useState(false);
  const [guideOpen, setGuideOpen] = useState(false);
  const [donateOpen, setDonateOpen] = useState(false);
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [cacheCleanOpen, setCacheCleanOpen] = useState(false);
  const [agentOpen, setAgentOpen] = useState(false);
  const [dashboardOpen, setDashboardOpen] = useState(false);
  const [dataOpen, setDataOpen] = useState(false);
  const [installToolsOpen, setInstallToolsOpen] = useState(false); // 已废弃：环境安装已合并到 Agent 管理
  const [dotGuideOpen, setDotGuideOpen] = useState(false);
  const [mcpOpen, setMcpOpen] = useState(false);
  const [mcpServers, setMcpServers] = useState<any[]>([]);
  const [mcpServerTools, setMcpServerTools] = useState<Record<string, string[]>>({});
  const [mcpEditing, setMcpEditing] = useState<any>(null);
  const [mcpFeedback, setMcpFeedback] = useState<{msg:string, ok:boolean}|null>(null);
  const [mcpBusy, setMcpBusy] = useState(false);
  const [mcpTab, setMcpTab] = useState<'presets' | 'discover'>('presets');
  const [mcpSearch, setMcpSearch] = useState('');
  const [mcpDiscoverResults, setMcpDiscoverResults] = useState<any[]>([]);
  const [mcpDiscoverLoading, setMcpDiscoverLoading] = useState(false);
  const [mcpDiscoverPage, setMcpDiscoverPage] = useState(1);
  const [keyFor, setKeyFor] = useState<string | null>(null);
  const [switching, setSwitching] = useState<string | null>(null);
  const [newP, setNewP] = useState({ id: '', name: '', base_url: '', icon: '🟢', category: 'domestic' });
  const [keyVal, setKeyVal] = useState('');
  const [showKey, setShowKey] = useState(false);
  const [showQcKeys, setShowQcKeys] = useState<Record<string, boolean>>({});

  // API Key 弹窗打开时重置遮蔽状态
  useEffect(() => { if (keyFor) setShowKey(false); }, [keyFor]);
  const [hideInstallBanner, setHideInstallBanner] = useState(false);
  const [downloadOpen, setDownloadOpen] = useState(false);
  const [downloadToolId, setDownloadToolId] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [updateOpen, setUpdateOpen] = useState(false);
  const [isUpdateAvailable, setIsUpdateAvailable] = useState(false);
  const [updateChecking, setUpdateChecking] = useState(false);
  const [latestVersion, setLatestVersion] = useState<string>('');
  const [currentVersion, setCurrentVersion] = useState('');
  const [downloadUrl, setDownloadUrl] = useState('');
  const [downloadProgress, setDownloadProgress] = useState<{ progress: number; downloaded: number; total: number; status?: string; error?: string } | null>(null);
  const [themeOpen, setThemeOpen] = useState(false);
  const [addProviderOpen, setAddProviderOpen] = useState(false);
  const [skillsModalOpen, setSkillsModalOpen] = useState(false);
  const [bundledSkillsOpen, setBundledSkillsOpen] = useState(false);
  const [freeQuotaOpen, setFreeQuotaOpen] = useState(false);
  const [mcpModalOpen, setMcpModalOpen] = useState(false);
  const [mcpToolCount, setMcpToolCount] = useState(0);
  const [auditOpen, setAuditOpen] = useState(false);
  const [providerModalOpen, setProviderModalOpen] = useState(false);
  const [quickConfigOpen, setQuickConfigOpen] = useState(false);
  const [customConfigOpen, setCustomConfigOpen] = useState(false);
  const [quickSwitchOpen, setQuickSwitchOpen] = useState(false);
  const [freePriority, setFreePriority] = useState(false);

  /* ── 用户登录状态 ── */
  const [user, setUser] = useState<{ id: number; name: string; avatar_url?: string } | null>(null);
  const [loginOpen, setLoginOpen] = useState(false);
  const [loginTab, setLoginTab] = useState<'login'|'register'>('login');
  const [loginForm, setLoginForm] = useState({ username: '', password: '' });
  const [registerForm, setRegisterForm] = useState({ username: '', email: '', password: '' });
  const [loginLoading, setLoginLoading] = useState(false);
  const [loginError, setLoginError] = useState('');
  const [userProfileOpen, setUserProfileOpen] = useState(false);

  /* ── 一键配置：每个 Provider 的编辑状态 ── */
  const [qcProviders, setQcProviders] = useState<Provider[]>([]);
  const [qcEditing, setQcEditing] = useState<Record<string, {api_key: string; base_url: string; model: string}>>({});
  // 根据模型名推断能力文字标签
  // 获取模型标签 + 可用性 emoji
  // 返回 { label, emoji, available }
  const getModelInfo = (id: string): { label: string; emoji: string; available: boolean } => {
    const n = id.toLowerCase();
    let label = '';
    if (n.includes('code')) label = t('model.cap.code');
    else if (n.includes('thinking')) label = t('model.cap.thinking');
    else if (n.includes('lite') || n.includes('flash') || n.includes('mini')) label = t('model.cap.lite');
    else if (n.includes('pro') || n.includes('plus') || n.includes('max')) label = t('model.cap.pro');
    else if (n.includes('k2') || n.includes('kimi')) label = t('model.cap.long');

    // 是否支持聊天
    if (n.includes('lite')) {
      return { label, emoji: '❌', available: false };
    }
    const noChat = ['embedding', 'vision', 'audio', 'tts', 'whisper',
      'seedance', 'seedream', 'seed3d', 'seededit',
      'translation', 'smart-router', 'character', 'ui-tars',
      'browsing', 'seaweed', 'wan2-1', 'hitema', 'hyper3d',
      'qwen2-5-72b', 'qwen3-0-6b', 'qwen3-8b', 'qwen3-14b', 'qwen3-32b',
      'mistral-7b', 'glm-4-5-air', 'glm-4-7', 'glm-5-2'];
    if (noChat.some(k => n.includes(k))) {
      return { label, emoji: '❌', available: false };
    }
    // 是否支持 function calling
    const fcKws = ['functioncall', 'r1', 'seed-evolving', 'seed-2-0-pro',
      'seed-2-1', 'seed-1-6-thinking', 'deepseek-r1', 'claude-3', 'claude-3.5',
      'claude-sonnet', 'claude-opus', 'claude-haiku', 'gpt-4o', 'gpt-4-turbo',
      'gemini-1.5', 'gemini-2', 'qwen-vl', 'qwen2-vl', 'qwen2.5-vl', 'glm-4v',
      'seed-2-0-code', 'seed-2-0-mini', 'seed-1-6-flash'];
    const isFC = fcKws.some(k => n.includes(k));
    return { label, emoji: isFC ? '✅' : '🟇', available: true };
  };

  const modelLabel = (id: string) => getModelInfo(id).label;

  // 检测字符串是否像 API Key（UUID 格式或 sk-xxx 格式或超长无特征字符串）
  // 防止用户/历史数据把 API Key 误存进 model_mapping
  const isApiKeyLike = (s: string | undefined | null): boolean => {
    if (!s) return false;
    const t = s.trim();
    if (!t) return false;
    // UUID 格式（如 0f929b81-c9a6-4996-86b3-e9cc78423687）
    if (/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(t)) return true;
    // sk-xxx 格式（OpenAI / OpenRouter 等）
    if (/^sk-[a-zA-Z0-9_-]{20,}$/.test(t)) return true;
    // 超长无特征字符串（>40 字符且无常见模型分隔符）
    if (t.length > 40 && !/[-_./]/.test(t)) return true;
    return false;
  };

  // API Key 格式校验提示
  // 根据 provider 和输入的 key 返回提示文案
  const KNOWN_KEY_PREFIXES: Record<string, string> = {
    openai: 'sk-…',
    volcengine: t('apikey.format.volcengine'),
    deepseek: 'sk-…',
    azure: 'API Key',
    openrouter: 'sk-or-…',
    anthropic: 'sk-ant-…',
    google: 'AIza…',
    'eake-api': 'sk-…',
  };
  const getKeyHint = (providerId: string, value: string): { text: string; type: string } => {
    const keyVal = (value || '').trim();
    if (!keyVal) {
      const prefix = KNOWN_KEY_PREFIXES[providerId];
      const name = providers.find(p => p.id === providerId)?.name || providerId;
      return { text: `${name}${t('apikey.format.info')}${prefix || t('apikey.format.doc')}`, type: 'info' };
    }
    if (keyVal.length < 8) return { text: t('apikey.format.short'), type: 'err' };
    // 检查是否明显是 URL
    if (keyVal.startsWith('http://') || keyVal.startsWith('https://')) return { text: t('apikey.format.url'), type: 'err' };
    // 检查是否包含中文
    if (/[一-鿿]/.test(keyVal)) return { text: t('apikey.format.chinese'), type: 'err' };
    // 检查常见前缀
    if (providerId === 'volcengine' && !/^[0-9a-f]{8}-/i.test(keyVal)) return { text: t('apikey.format.volcHint'), type: 'err' };
    if (providerId === 'openai' && !keyVal.startsWith('sk-')) return { text: t('apikey.format.openaiHint'), type: 'info' };
    if (providerId === 'deepseek' && !keyVal.startsWith('sk-')) return { text: t('apikey.format.deepseekHint'), type: 'info' };
    return { text: t('apikey.format.ok'), type: 'ok' };
  };

  // 检测模型名是否支持聊天（排除 embedding/vision/视频生成/lite 等只能专用接口的模型）
  // 防止用户把不能聊天的模型保存为默认模型导致 API 报错
  const NO_CHAT_KEYWORDS = [
    'embedding', 'vision', 'audio', 'tts', 'whisper',
    'seedance', 'seedream', 'seed3d', 'seededit',
    'translation', 'smart-router', 'character', 'ui-tars',
    'browsing', 'seaweed', 'wan2-1', 'hitema', 'hyper3d',
    'qwen2-5-72b', 'qwen3-0-6b', 'qwen3-8b', 'qwen3-14b', 'qwen3-32b',
    'mistral-7b', 'glm-4-5-air', 'glm-4-7', 'glm-5-2',
  ];
  const isChatCapable = (modelName: string | undefined | null): boolean => {
    if (!modelName) return false;
    const lower = modelName.toLowerCase();
    if (lower.includes('lite')) return false;  // MEMORY: 豆包 lite 不支持 function calling/聊天
    if (NO_CHAT_KEYWORDS.some(k => lower.includes(k))) return false;
    return true;
  };

  // 预设默认模型列表（未刷新前用）—— 只有 eaKe API 有
  const DEFAULT_EAKE_MODELS: ModelCapability[] = [
    {id:'doubao-seed-2.1-pro-260628', name:'豆包 Pro 2.1 260628', function_calling:true},
    {id:'doubao-seed-2.0-pro', name:'豆包 Pro 2.0', function_calling:true},
    {id:'doubao-seed-2.0-lite', name:'豆包 Lite 2.0', function_calling:false},
    {id:'doubao-seed-2.0-code', name:'豆包 Code 2.0', function_calling:true},
    {id:'doubao-seed-1.6-thinking', name:'豆包思考 1.6', function_calling:true},
    {id:'doubao-seed-1.6', name:'豆包 1.6', function_calling:true},
    {id:'doubao-seed-1.6-flash', name:'豆包 Flash 1.6', function_calling:false},
    {id:'doubao-seed-code', name:'豆包 Code', function_calling:true},
    {id:'doubao-pro-128k', name:'豆包 Pro 128K', function_calling:true},
    {id:'doubao-pro-32k', name:'豆包 Pro 32K', function_calling:true},
    {id:'doubao-pro-4k', name:'豆包 Pro 4K', function_calling:true},
    {id:'doubao-lite-128k', name:'豆包 Lite 128K', function_calling:false},
    {id:'doubao-lite-32k', name:'豆包 Lite 32K', function_calling:false},
    {id:'doubao-lite-4k', name:'豆包 Lite 4K', function_calling:false},
    {id:'deepseek-v4-pro', name:'DeepSeek V4 Pro', function_calling:true},
    {id:'deepseek-v4-flash', name:'DeepSeek V4 Flash', function_calling:false},
    {id:'kimi-k2.6', name:'Kimi K2.6', function_calling:true},
    {id:'kimi-k2.7-code', name:'Kimi Code K2.7', function_calling:true},
    {id:'glm-5.2', name:'GLM 5.2', function_calling:true},
    {id:'minimax-m3', name:'MiniMax M3', function_calling:true},
    {id:'minimax-m2.7', name:'MiniMax M2.7', function_calling:true},
  ];

  const [providerModels, setProviderModels] = useState<Record<string, ModelCapability[]>>({
    'eake-api': DEFAULT_EAKE_MODELS,
  });
  const [loadingModels, setLoadingModels] = useState<Record<string, boolean>>({});
  const [fetchingAllModels, setFetchingAllModels] = useState(false);

  /* ── 一键切换：每个工具当前激活的 Provider ── */
  const [qsSelected, setQsSelected] = useState<Record<string, string>>({});
  const [themeMode, setThemeMode] = useState<'system' | 'dark' | 'light'>('dark');
  const [terminalTool, setTerminalTool] = useState<string | null>(null);
  const [activeView, setActiveView] = useState<string>(() => localStorage.getItem('codexhub-activeView') || 'chat');
  const [realAgentMode, setRealAgentMode] = useState(false); // true = 真实 Agent 对话
  const [realAgentId, setRealAgentId] = useState<string>(''); // 选中的 Agent ID
  const [realAgentMsg, setRealAgentMsg] = useState<string>(''); // 首条消息
  const [currentSession, setCurrentSession] = useState<any>(null);
  /* 浏览器式标签页：每个 tab 关联一个 sessionId（普通对象，方便传给子组件） */
  const [tabs, setTabs] = useState<TabItem[]>(() => [{ id: 'tab-1', sessionId: '', title: '新对话' }]);
  const [activeTabId, setActiveTabId] = useState<string>('tab-1');
  /* 每个标签的后台运行状态：切换话题后原任务继续跑，标签上保留运行指示 */
  const [runningTabs, setRunningTabs] = useState<Record<string, boolean>>({});
  /* 当前 session 标题变化时同步到对应 tab（按 sessionId 精确匹配，不覆写别的标签） */
  useEffect(() => {
    if (!currentSession) return;
    const sid = currentSession.id;
    setTabs(prev => prev.map(t => (t.sessionId === sid && t.kind !== 'preview')
      ? { ...t, title: currentSession.title || t.title || '新对话' }
      : t));
  }, [currentSession?.id, currentSession?.title]);
  /* 当前激活标签（含预览标签），用于在 main 区决定渲染 ChatMain 还是 PreviewTab */
  const activeTab = tabs.find(t => t.id === activeTabId);
  // Phase A: 任务链 trace 累加器（常驻，跨视图切换不丢数据）
  const [traceNodes, setTraceNodes] = useState<TraceNode[]>([]);
  const [sessions, setSessions] = useState<any[]>([]);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(true);
  const [sidebarGroupCollapsed, setSidebarGroupCollapsed] = useState<Record<string, boolean>>({});
  /* 右侧栏：概述 / 预览 + 收起 —— 默认永远收起，仅在「内容驱动触发」命中 chat_done 后自动展开 */
  const [rightOpen, setRightOpen] = useState<boolean>(false);
  const [rightTab, setRightTab] = useState<'overview' | 'glance' | 'preview'>('overview');
  const [previewMsg, setPreviewMsg] = useState<any>(null);
  /* 硬兜底：每次 mount 把 rightOpen 重置为 false（防 React Fast Refresh 残留状态 / localStorage 旧值 / 已签名 exe 残留） */
  useEffect(() => { setRightOpen(false); }, []);

  /* ── 加载当前工具的会话列表（切换工具 / 首次进入主界面 / 登录登出） ── */
  useEffect(() => {
    if (phase === 'main') {
      loadSessions(activeTool);
    }
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeTool, phase, user?.id]);

  /* ── 侧边栏分组菜单 ── */
  const SIDEBAR_GROUPS = [
    { id: 'conversation', label: t('sidebar.conversation'), children: [
      { id: 'new-chat', label: t('sidebar.newChatAlt') },
      { id: 'recent', label: t('sidebar.recentAlt') },
    ]},
    { id: 'model', label: t('sidebar.model'), children: [
      { id: 'free-quota', label: t('sidebar.freeQuota') },
      { id: 'quick-config', label: t('sidebar.quickConfig') },
      { id: 'custom-config', label: t('sidebar.customConfig') },
      { id: 'quick-switch', label: t('sidebar.quickSwitch') },
    ]},
    { id: 'tools', label: t('sidebar.tools'), children: [
      { id: 'memory', label: t('sidebar.memory') },
      { id: 'skills', label: t('sidebar.skills') },
      { id: 'mcp', label: t('sidebar.mcp') },
      { id: 'terminal-manager', label: t('sidebar.terminalManager') },
      { id: 'agent-management', label: t('sidebar.agentManage') },
      { id: 'data', label: t('sidebar.data') },
    ]},
    { id: 'settings', label: t('sidebar.settings'), children: [
      { id: 'theme', label: t('sidebar.appearance') },
      { id: 'check-update', label: t('sidebar.checkUpdate') },
      { id: 'donate', label: t('sidebar.donate') },
      { id: 'about', label: t('settings.about') },
      { id: 'feedback', label: t('sidebar.feedback') },
      { id: 'guide', label: t('sidebar.guide') },
      { id: 'clear-cache', label: t('sidebar.clearCache') },
    ]},
  ];
  const toggleSidebarGroup = (id: string) => {
    setSidebarGroupCollapsed(prev => ({ ...prev, [id]: !prev[id] }));
  };

  /* 通用 input 样式 */
  const inp = {
    padding:'8px 10px', borderRadius:6, border:'1px solid var(--border)',
    background:'var(--card)', color:'var(--text)', fontSize:13, width:'100%', boxSizing:'border-box' as const,
  };

  /* 未安装工具数量 */
  const notInstalledCount = detectResults.length - installed.length;

  /* ── MCP 数据加载 ── */
  useEffect(() => { if (mcpOpen) loadMcp(); }, [mcpOpen]);



  /* ── 检测流程 ── */
  const startDetect = async () => {
    setPhase('detecting');
    setDetectResults([]);
    setDetectDone(false);
    const results = await invoke('detect_tools_detail') as ToolDetectResult[];
    for (let i = 0; i < results.length; i++) {
      setDetectProgress({ current: i + 1, total: results.length, toolName: results[i].tool_id });
      setDetectResults(results.slice(0, i + 1));
      await new Promise(res => setTimeout(res, 300));
    }
    const installedList = results.filter(r => r.installed).map(r => r.tool_id);
    setInstalled(installedList);
    // 保存检测缓存,下次启动直接跳过检测
    const cache = results.map(r => [r.tool_id, r.installed]);
    await invoke('save_detection_cache', { results: cache });
    setDetectDone(true);
  };

  // 清除检测缓存并重新检测（红点引导用）
  const recheckWithClear = async () => {
    setDotGuideOpen(false);
    try {
      await invoke('clear_detection_cache');
      const det = await invoke('detect_tools_detail') as ToolDetectResult[];
      setDetectResults(det);
      setInstalled(det.filter(r => r.installed).map(r => r.tool_id));
      await invoke('save_detection_cache', { results: det.map(r => [r.tool_id, r.installed]) });
      showToast(t('toast.cacheCleared'));
    } catch (e: any) {
      showToast(t('toast.redetectFail') + (e?.message || e));
    }
  };

  const enterMain = async () => {
    const [t, p] = await Promise.all([
      invoke('get_cli_tools'), invoke('get_providers'),
    ]);
    setTools(t as CliTool[]); setProviders(p as Provider[]);
    setPhase('main');
    // 进入主界面后恢复当前工具的会话
    loadSessions(activeTool);
  };

  const loadMcp = async () => {
    try {
      const servers = await invoke('get_mcp_servers') as any[];
      setMcpServers(servers);
      try {
        const r = await invoke('get_mcp_tools') as any;
        setMcpToolCount(r?.count ?? 0);
      } catch(e) { console.error('get_mcp_tools failed', e); }
      // 从运行时注册表读取已发现的工具（会话启动/刷新工具时已填充），按 server 分组展示
      try {
        const disc = await invoke('get_discovered_mcp_tools') as any;
        const serversMap = disc?.servers ?? {};
        const map: Record<string, string[]> = {};
        for (const [sid, tools] of Object.entries(serversMap)) {
          map[sid] = (tools as string[]).map((t: string) => t);
        }
        setMcpServerTools(map);
      } catch(e) { console.error('get_discovered_mcp_tools failed', e); }
    } catch(e) { console.error('loadMcp failed', e); }
  };

  const loadData = async () => {
    const [t, p, det, fp] = await Promise.all([
      invoke('get_cli_tools'), invoke('get_providers'), invoke('detect_tools_detail'),
      invoke('get_free_quota_priority').catch(() => false),
    ]);
    setTools(t as CliTool[]); setProviders(p as Provider[]);
    setDetectResults(det as ToolDetectResult[]);
    setFreePriority(!!fp);
    setInstalled((det as ToolDetectResult[]).filter(r => r.installed).map(r => r.tool_id));
  };

  const handleFreePriority = async (enabled: boolean) => {
    try {
      const msg = await invoke<string>('set_free_quota_priority', { enabled });
      setFreePriority(enabled);
      showToast(msg);
      await loadData();
    } catch (e: any) {
      showToast('切换失败: ' + (e?.message || e));
    }
  };

  /* ── 版本检测 & 更新 ── */
  const checkVersion = async () => {
    setSettingsOpen(false);
    setUpdateOpen(true);
    setUpdateChecking(true);
    setLatestVersion('');
    try {
      const cur = await invoke('get_app_version') as string;
      setCurrentVersion(cur);
      const info = await invoke('check_latest_version') as any;
      const latest = info.version || '';
      setLatestVersion(latest);
      setDownloadUrl(info.download_url || '');
      // 版本比较:只有新版本才标记为可更新
      if (latest && compareVersions(latest, cur) > 0) {
        setIsUpdateAvailable(true);
      } else {
        setIsUpdateAvailable(false);
      }
      setUpdateChecking(false);
    } catch (e: any) {
      setUpdateChecking(false);
      setToast(t('toast.versionFail') + e.message);
    }
  };

  const handleDownloadUpdate = () => {
    setDownloadProgress({ progress: 0, downloaded: 0, total: 0, status: 'starting' });
    invoke('download_and_install', { url: downloadUrl }).then(() => {
      // Don't close modal immediately - let progress bar show completion
      setTimeout(() => { setUpdateOpen(false); setDownloadProgress(null); }, 2000);
    }).catch((e: any) => {
      setToast(t('toast.downloadFail') + (e?.message || e));
      // 错误时5秒后自动关闭弹窗
      setTimeout(() => { setUpdateOpen(false); setDownloadProgress(null); }, 5000);
    });
  };


  /* ── 登录处理 ── */
  const handleLogin = async () => {
    setLoginLoading(true);
    try {
      const res = await fetch('https://agent.eake.cn/genhub-login.php', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          username: loginForm.username,
          password: loginForm.password
        })
      });
      const data = await res.json();
      if (!res.ok || !data.success) {
        throw new Error(data.error || t('login.fail'));
      }
      const userData = { id: data.id, name: data.name, avatar_url: data.avatar_urls?.['48'] };
      setUser(userData);
      localStorage.setItem('genhub-user', JSON.stringify(userData));
      setLoginOpen(false);
      setLoginForm({ username: '', password: '' });
      showToast(t('toast.loginSuccess'));
    } catch (e: any) {
      const raw = String(e?.message || t('toast.loginFail'));
      setLoginError(raw.replace(/<[^>]*>/g, '').replace(/&nbsp;/g, ' ').replace(/\s+/g, ' ').trim());
    } finally {
      setLoginLoading(false);
    }
  };

  const handleRegister = async () => {
    if (!registerForm.username || !registerForm.email || !registerForm.password) {
      setLoginError(t('toast.fillAllFields'));
      return;
    }
    setLoginLoading(true);
    setLoginError('');
    try {
      const res = await fetch('https://agent.eake.cn/genhub-register.php', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(registerForm)
      });
      const data = await res.json();
      if (!res.ok || !data.success) {
        throw new Error(data.error || t('register.fail'));
      }
      showToast(t('toast.registerSuccess'));
      setLoginTab('login');
      setLoginForm({ username: registerForm.username, password: '' });
      setRegisterForm({ username: '', email: '', password: '' });
    } catch (e: any) {
      setLoginError(e?.message || t('toast.registerFail'));
    } finally {
      setLoginLoading(false);
    }
  };

  const handleLogout = () => {
    setUser(null);
    localStorage.removeItem('genhub-user');
    // 登出立即清掉当前账号的会话，避免退出后仍显示历史对话
    setSessions([]);
    setCurrentSession(null);
    showToast(t('toast.logout'));
  };

  const handleRequestRealAgent = (agentId: string, msg: string) => {
    setRealAgentId(agentId);
    setRealAgentMsg(msg);
    setRealAgentMode(true);
  };

  /* ── 监听下载进度 ── */
  useEffect(() => {
    let unsubscribe: (() => void) | undefined;
    listen('codexhub_download_progress', (event: any) => {
      setDownloadProgress(event.payload);
    }).then((unsub) => { unsubscribe = unsub; });
    return () => { if (unsubscribe) unsubscribe(); };
  }, []);

  /* ── 监听 genhub:// 深链安装结果（Skills中心 一键安装） ── */
  useEffect(() => {
    let unsubscribe: (() => void) | undefined;
    listen('codexhub-toast', (event: any) => {
      setToast(event.payload.message);
      setTimeout(() => setToast(null), 5000);
    }).then((unsub) => { unsubscribe = unsub; });
    return () => { if (unsubscribe) unsubscribe(); };
  }, []);

  /* ── Phase A: 任务链 trace 事件监听（常驻） ── */
  useEffect(() => {
    let unStart: (() => void) | undefined;
    let unNode: (() => void) | undefined;
    listen('trace_session_start', () => { setTraceNodes([]); })
      .then((un) => { unStart = un; });
    listen('trace_node', (event: any) => {
      setTraceNodes((prev) => [...prev, event.payload as TraceNode]);
    }).then((un) => { unNode = un; });
    return () => { if (unStart) unStart(); if (unNode) unNode(); };
  }, []);

  // 应用主题（只设置 data-theme，CSS 变量在 App.css 统一管理）
  const applyTheme = (mode: string) => {
    document.documentElement.setAttribute('data-theme', mode);
  };

  // 初始化主题（用 useLayoutEffect 确保在首次渲染前应用）
  const initTheme = () => {
    const saved = localStorage.getItem('codexhub-theme') as 'system'|'dark'|'light'|null;
    if (saved) {
      setThemeMode(saved);
      applyTheme(saved);
    } else {
      applyTheme('dark');
    }
  };
  useEffect(() => { initTheme(); }, []);

  /* ── 检查登录状态 ── */
  useEffect(() => {
    const saved = localStorage.getItem('genhub-user');
    if (saved) {
      try { setUser(JSON.parse(saved)); } catch {}
    }
  }, []);

  /* ── 启动检测:有缓存时直接判断,无需每次检测 ── */
  useEffect(() => {
    let mounted = true;
    const checkAndStart = async () => {
      try {
        // 读取本地缓存：风险同意标记 + 检测缓存
        const agreed = localStorage.getItem('codexhub-risk-agreed') === 'true';
        const detected = await invoke('has_detected_before') as boolean;
        console.log('[checkAndStart] agreed:', agreed, 'detected:', detected);
        
        if (agreed) {
          // 已同意风险 → 加载缓存数据后直接进主界面
          if (detected) {
            const cached = await invoke('load_detection_cache') as [string, boolean][];
            const results = cached.map(([tool_id, installed]) => ({
              tool_id, tool_name: tool_id, icon: '', installed, config_dir: '', command: ''
            }));
            const installedList = cached.filter(([, inst]) => inst).map(([tid]) => tid);
            setDetectResults(results);
            setInstalled(installedList);
          } else {
            // 无检测缓存：实时检测并持久化，避免红点永久显示"检测中"
            const det = await invoke('detect_tools_detail') as ToolDetectResult[];
            setDetectResults(det);
            setInstalled(det.filter(r => r.installed).map(r => r.tool_id));
            await invoke('save_detection_cache', { results: det.map(r => [r.tool_id, r.installed]) });
          }
          const [t, p] = await Promise.all([invoke('get_cli_tools'), invoke('get_providers')]);
          setTools(t as CliTool[]); setProviders(p as Provider[]);
          // 首次启动引导：仅当用户没跳过 & 没完成过 → 弹 4 步引导
          let needFirstRun = false;
          try {
            needFirstRun = localStorage.getItem('genhub.first_run.completed') !== '1';
          } catch (_) {}
          setPendingPhase(needFirstRun ? 'first_run' : 'main');
          setDataReady(true);
        } else {
          // 未同意 → 先进 welcome 页
          if (detected) {
            const cached = await invoke('load_detection_cache') as [string, boolean][];
            const results = cached.map(([tool_id, installed]) => ({
              tool_id, tool_name: tool_id, icon: '', installed, config_dir: '', command: ''
            }));
            const installedList = cached.filter(([, inst]) => inst).map(([tid]) => tid);
            setDetectResults(results);
            setInstalled(installedList);
          }
          const [t, p] = await Promise.all([invoke('get_cli_tools'), invoke('get_providers')]);
          setTools(t as CliTool[]); setProviders(p as Provider[]);
          // 未同意（首次）→ 强制走 first_run 引导
          setPendingPhase('first_run');
          setDataReady(true);
        }
      } catch (e) {
        if (mounted) {
          setPendingPhase('welcome');
          setDataReady(true);
        }
      }
    };
    checkAndStart();
    return () => { mounted = false; };
  }, []);

  /* ── 风险提示 ── */
  const handleRiskAgree = () => {
    localStorage.setItem('codexhub-risk-agreed', 'true');
    setRiskNoticeOpen(false);
    // 同意后执行检测
    startDetect();
  };

  const handleRiskDisagree = () => {
    setRiskNoticeOpen(false);
  };

  /* ── 交互 ── */
  const handleToolClick = (toolId: string) => {
    setActiveTool(toolId);
    try { localStorage.setItem('genhub-active-tool', toolId); } catch {}
    loadSessions(toolId);
  };

  const loadSessions = async (toolId: string) => {
    // 未登录不展示历史对话（含匿名会话）；只清列表，不动 currentSession，
    // 保证未登录仍能新建并继续当前对话。
    if (!user?.id) { setSessions([]); return; }
    try {
      const list = await invoke('get_chat_sessions', { toolId, userId: user?.id ?? null }) as any[];
      setSessions(list);
      // 初始空标签绑定到首个会话，保证多标签渲染下首屏即可收发消息
      if (list.length > 0) {
        setTabs(prev => prev.map(t => (!t.sessionId && t.kind !== 'preview')
          ? { ...t, sessionId: list[0].id, title: list[0].title || t.title || '新对话' }
          : t));
      }
      setCurrentSession((prev: any) => {
        if (prev && list.some(s => s.id === prev.id)) return prev;
        return list.length > 0 ? list[0] : null;
      });
    } catch (e) { console.error('[App] loadSessions failed:', e); }
  };

  const handleRenameSession = async (sessionId: string, title: string) => {
    try {
      await invoke('rename_chat_session', { sessionId, title });
      loadSessions(activeTool);
    } catch (e) { console.error('[App] rename failed:', e); }
  };

  const handleDeleteSession = async (sessionId: string) => {
    try {
      await invoke('delete_chat_session', { sessionId });
      if (currentSession?.id === sessionId) setCurrentSession(null);
      loadSessions(activeTool);
    } catch (e) { console.error('[App] delete failed:', e); }
  };

  /* 标签页 handlers */
  const handleSwitchTab = (tabId: string) => {
    const tab = tabs.find(t => t.id === tabId);
    if (!tab || tabId === activeTabId) return;
    setActiveTabId(tabId);
    const target = sessions.find((s: any) => s.id === tab.sessionId);
    if (target) setCurrentSession(target);
  };
  const handleNewTab = async () => {
    try {
      const s = await invoke('create_chat_session', { toolId: activeTool, userId: user?.id ?? null }) as any;
      const newTabId = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      const title = s.title || '新对话';
      setTabs(prev => [...prev, { id: newTabId, sessionId: s.id, title }]);
      setActiveTabId(newTabId);
      setCurrentSession(s);
      loadSessions(activeTool);
    } catch (e) { showToast('创建会话失败: ' + e); }
  };
  const handleChatSessionChange = (tabId: string, s: any) => {
    if (!s) return;
    setTabs(prev => prev.map(t => t.id === tabId ? { ...t, sessionId: s.id, title: s.title || t.title || '新对话' } : t));
    if (tabId === activeTabId) setCurrentSession(s);
  };
  const handleCloseTab = (tabId: string) => {
    if (tabs.length <= 1) return;
    const idx = tabs.findIndex(t => t.id === tabId);
    const newTabs = tabs.filter(t => t.id !== tabId);
    setTabs(newTabs);
    setRunningTabs(prev => { const next = { ...prev }; delete next[tabId]; return next; });
    if (activeTabId === tabId) {
      const fallback = newTabs[Math.max(0, idx - 1)];
      setActiveTabId(fallback.id);
      const target = sessions.find((s: any) => s.id === fallback.sessionId);
      if (target) setCurrentSession(target);
    }
  };
  const handleRenameTab = (tabId: string, title: string) => {
    const tab = tabs.find(t => t.id === tabId);
    if (!tab || !tab.sessionId) return;
    setTabs(prev => prev.map(t => t.id === tabId ? { ...t, title } : t));
    if (currentSession?.id === tab.sessionId) setCurrentSession({ ...currentSession, title });
    handleRenameSession(tab.sessionId, title);
  };

  /* 历史话题下拉：已在标签中则切过去，否则切当前标签到该话题 */
  const handleSelectSessionFromBar = (s: any) => {
    const existing = tabs.find(t => t.sessionId === s.id && t.kind !== 'preview');
    if (existing) {
      setActiveTabId(existing.id);
      setCurrentSession(s);
      return;
    }
    setTabs(prev => prev.map(t => t.id === activeTabId ? { ...t, sessionId: s.id, title: s.title || t.title || '新对话' } : t));
    setCurrentSession(s);
  };

  /* 删除当前标签对应话题 */
  const handleDeleteActiveTab = async () => {
    const tab = tabs.find(t => t.id === activeTabId);
    if (!tab?.sessionId) return;
    try {
      await invoke('delete_chat_session', { sessionId: tab.sessionId });
      loadSessions(activeTool);
      if (tabs.length <= 1) {
        await handleNewTab();
      } else {
        handleCloseTab(tab.id);
      }
      showToast('会话已删除');
      setTimeout(() => showToast(''), 3000);
    } catch (e) { showToast('删除失败'); }
  };

  /* 新建预览标签：独立的 preview 类型，不关联 session；可选传入 url（Agent 调用时） */
  const handleNewPreviewTab = (url?: string) => {
    const newTabId = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    setTabs(prev => [...prev, { id: newTabId, kind: 'preview', sessionId: '', title: '预览', url: url && url.trim() ? url.trim() : 'http://localhost:5173' }]);
    setActiveTabId(newTabId);
  };
  const updateTabUrl = (tabId: string, url: string) => {
    setTabs(prev => prev.map(t => t.id === tabId ? { ...t, url } : t));
  };

  /* Ctrl+T 新建对话 / Ctrl+W 关闭当前 / Ctrl+Alt+B 新建预览 */
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;
      const alt = e.altKey;
      if (!ctrl && !alt) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) return;
      if (ctrl && (e.key === 't' || e.key === 'T')) { e.preventDefault(); handleNewTab(); }
      else if (ctrl && (e.key === 'w' || e.key === 'W')) { e.preventDefault(); handleCloseTab(activeTabId); }
      else if (alt && (e.key === 'b' || e.key === 'B')) { e.preventDefault(); handleNewPreviewTab(); }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeTabId, tabs, sessions, activeTool, user]);

  /* Agent 调用：监听 open-preview-tab 事件，打开应用内预览标签（iframe 浏览器） */
  useEffect(() => {
    const un = listen('open-preview-tab', (e: any) => {
      const p = e?.payload;
      handleNewPreviewTab(typeof p === 'string' ? p : undefined);
    });
    return () => { un.then((u: any) => u()); };
  }, []);

  const handleToolDblClick = (toolId: string) => {
    if (installed.includes(toolId)) {
      setTerminalTool(toolId);
    } else {
      setDownloadToolId(toolId);
      setDownloadOpen(true);
    }
  };

  /* ── 内置下载页数据 ── */
  const DOWNLOAD_ITEMS = [
    { id:'claude-code', name:'Claude Code', desc:'Anthropic 官方 AI 编程助手', icon:'claude-code', url:'https://docs.anthropic.com/en/docs/claude-code/overview', installCmd:'npm install -g @anthropic-ai/claude-code' },
    { id:'codex', name:'Codex CLI', desc:'OpenAI 官方命令行工具', icon:'codex', url:'https://openai.com/index/codex/', installCmd:'npm install -g @openai/codex' },
    { id:'gemini-cli', name:'Gemini CLI', desc:'Google Gemini 命令行工具', icon:'gemini-cli', url:'https://github.com/google-gemini/gemini-cli', installCmd:'npm install -g @google/gemini-cli' },
    { id:'opencode', name:'OpenCode', desc:'开源 AI 编程助手', icon:'opencode', url:'https://github.com/opencode-ai/opencode', installCmd:'npm install -g opencode-ai' },
    { id:'openclaw', name:'OpenClaw', desc:'开源 AI Agent 平台', icon:'openclaw', url:'https://github.com/openclaw/openclaw', installCmd:'npm install -g openclaw' },
    { id:'hermes-agent', name:'Hermes Agent', desc:'自主 AI 编程助手', icon:'hermes-agent', url:'https://github.com/hermes-engineer/hermes', installCmd:'npm install -g hermes-agent' },
  ];

  const doSwitch = async (pid: string, force?: boolean) => {
    if (switching) return;
    setSwitching(pid);
    try {
      const pv = providers.find(p => p.id === pid);
      // force=true 时跳过 key 检查(saveKey 刚存完 key,state 还没刷新)
      if (!force && !pv?.api_key) { setKeyFor(pid); return; }
      await invoke('activate_provider_for_tool', { toolId: activeTool, providerId: pid });
      await loadData();
    } catch (e) {
      const errMsg = e instanceof Error ? e.message : String(e);
      setToast(t('toast.switchFail') + errMsg);
      setTimeout(() => setToast(null), 3000);
    } finally { setSwitching(null); }
  };

  const saveKey = async (pid: string) => {
    if (!keyVal.trim()) { alert(t('toast.keyEmpty')); return; }
    try {
      // 1. 先保存 Key 到数据库
      await invoke('set_provider_api_key', { providerId: pid, apiKey: keyVal.trim() });
      // 2. 关闭弹窗
      setKeyVal(''); setKeyFor(null);
      // 3. 强制切换(force=true 跳过前端 key 检查,后端会校验)
      await doSwitch(pid, true);
      setToast(t('toast.keySaved'));
      setTimeout(() => setToast(null), 2500);
    } catch (e) {
      const errMsg = e instanceof Error ? e.message : String(e);
      setToast(t('toast.saveFail') + errMsg);
      setTimeout(() => setToast(null), 3000);
    }
  };

  const addProv = async () => {
    if (!newP.id.trim() || !newP.name.trim() || !newP.base_url.trim()) return;
    await invoke('add_provider', {
      id: newP.id.trim(), name: newP.name.trim(),
      baseUrl: newP.base_url.trim(), icon: newP.icon, category: newP.category,
    });
    setNewP({ id: '', name: '', base_url: '', icon: '🟢', category: 'domestic' });
    setAddOpen(false); await loadData();
  };

  const delProv = async (id: string) => {
    await invoke('delete_provider', { id }); await loadData();
  };

  const exportCfg = async () => {
    try {
      const data = await invoke('export_all_configs') as string;
      const path = await save({
        defaultPath: `codexhub-${new Date().toISOString().slice(0,10)}.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      });
      if (path) {
        await writeTextFile(path, data);
        showToast(t('toast.exportSuccess'));
      }
    } catch (e: any) {
      showToast(t('toast.exportFail') + (e?.message || e));
    }
  };

  /* ── 派生数据 ── */
  const cur    = tools.find(t => t.id === activeTool);
  const activePid = cur?.active_provider_id;
  const activeP   = providers.find(p => p.id === activePid);
  const curDetect = detectResults.find(r => r.tool_id === activeTool);
  const domProvs  = providers; // 显示所有 Provider

  /* ═══════════════════════════════════════════
     辅助函数
     ═══════════════════════════════════════════ */
  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 5000);
  }, []);

  /* 首次启动：自检免 Key 免费 Provider，只填入并启用实测可用者 */
  const freeBootstrapRef = useRef(false);
  useEffect(() => {
    if (freeBootstrapRef.current) return;
    freeBootstrapRef.current = true;
    (async () => {
      try {
        const r = await invoke<{
          checked: number; usable: string[]; activated: string | null; removed: string[];
        }>('bootstrap_free_quota');
        if (r.activated) {
          showToast(`免费额度自检：已启用 ${r.activated}（可用 ${r.usable.length}/${r.checked} 家）`);
        } else if (r.checked > 0) {
          showToast('免费额度自检：暂无可用免 Key Provider，继续使用自有 Key');
        }
        await loadData();
      } catch (e) { console.error('[freeQuota bootstrap]', e); }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /* 清除缓存 */
  const handleClearCache = async () => {
    if (!confirm(t('confirm.clearCache'))) return;
    try {
      await invoke('clear_all_cache');
      showToast(t('toast.cacheClearSuccess'));
      await loadData();
    } catch (e: any) {
      showToast(t('toast.cacheClearFail') + (e?.message || e));
    }
  };

  /* ═══════════════════════════════════════════
     渲染
     ═══════════════════════════════════════════ */

  /* - 启动闪屏 - */
  if (phase === 'splash') {
    return (
      <div className="splash-screen">
        <div className="splash-content">
          <div className="splash-logo-wrap">
            <img src="/icon.png" alt="GenHub" className="splash-logo" />
            <div className="splash-logo-glow" />
          </div>
          <h1 className="splash-title">GenHub</h1>
          <p className="splash-welcome">{t('splash.welcome')}</p>
          <div className="splash-tip">{splashTips[splashTip]}</div>
          <div className="splash-progress-wrap">
            <div className="splash-progress-bar" style={{ width: `${splashProgress}%` }} />
          </div>
          <div className="splash-progress-pct">{splashProgress}%</div>
          <div style={{marginTop:16,fontSize:11,color:'var(--text-dim)',textAlign:'center',opacity:0.7}}>{t('splash.company')}</div>

        </div>
      </div>
    );
  }

  /* - 欢迎页 - */
  if (phase === 'first_run') {
    return (
      <FirstRunGuide
        onComplete={() => {
          // 完成后：把 welcome 设为 pendingPhase，让现有逻辑再走一遍（带欢迎页）
          try { localStorage.setItem('genhub.first_run.completed', '1'); } catch (_) {}
          setPendingPhase('welcome');
          setPhase('welcome');
        }}
        onSkipToOldWelcome={() => {
          setPendingPhase('welcome');
          setPhase('welcome');
        }}
      />
    );
  }

  if (phase === 'welcome') {
    return (
      <div className="welcome-page">
        <div className="welcome-container">
          <div className="welcome-logo">
            <img src="/icon.png" alt="GenHub" className="welcome-img" />
          </div>
          <p className="welcome-greeting">{t('welcome.greeting')}</p>
          <h1 className="welcome-title">GenHub</h1>
          <p className="welcome-sub">{t('welcome.subtitle')}</p>
          <div className="welcome-features">
            <div className="wf-item"><span className="wf-icon">🔧</span><span>{t('welcome.feature1')}</span></div>
            <div className="wf-item"><span className="wf-icon">⚡</span><span>{t('welcome.feature2')}</span></div>
            <div className="wf-item"><span className="wf-icon">📦</span><span>{t('welcome.feature3')}</span></div>
            <div className="wf-item"><span className="wf-icon">🎯</span><span>{t('welcome.feature4')}</span></div>
          </div>
          <button className="btn-detect" onClick={() => { setPhase('detecting'); setRiskNoticeOpen(true); }}>{t('welcome.detect')}</button>

          <div style={{marginTop:56,fontSize:12,lineHeight:1.8,color:'#f59e0b',opacity:0.85}}>
            <div>{t('splash.company')}</div>
            <div>{t('welcome.reminder')}</div>
          </div>
        </div>
      </div>
    );
  }

  /* - 检测中 - */
  if (phase === 'detecting') {
    const pct = Math.round((detectProgress.current / detectProgress.total) * 100);
    const toolLabels: Record<string,string> = {
      'claude-code':'Claude Code','codex':'Codex','gemini-cli':'Gemini CLI',
      'opencode':'OpenCode','openclaw':'OpenClaw','hermes-agent':'Hermes Agent',
      'claude-desktop':'Claude Desktop','qoder-cli':'Qoder CLI',
      'env-node':'Node.js','env-npm':'npm','env-python':'Python',
      'env-git':'Git','env-pnpm':'pnpm','env-yarn':'Yarn','env-docker':'Docker',
    };
    return (
      <div className="welcome-page">
        <div className="welcome-container">
          <h2 style={{color:'#00f0ff',marginBottom:16}}>{t('detect.title')}</h2>
          <div style={{width:'80%',margin:'20px auto'}}>
            <div style={{background:'var(--bg3)',borderRadius:4,height:8,overflow:'hidden'}}>
              <div style={{width:`${pct}%`,height:'100%',background:'linear-gradient(90deg,#00f0ff,#a855f7)',transition:'width 0.3s'}} />
            </div>
            <div style={{color:'#aaa',fontSize:12,marginTop:8}}>
              {detectProgress.current}/{detectProgress.total} - {t('detect.progress')} {toolLabels[detectProgress.toolName] || detectProgress.toolName}...
            </div>
          </div>
          {detectResults.length > 0 && (
            <div style={{width:'80%',margin:'16px auto',textAlign:'left'}}>
              {detectResults.map(r => {
                const isInstalling = installingTool === r.tool_id;
                const NPM_PKG: Record<string, string> = {
                  'env-yarn': 'yarn',
                  'claude-code': '@anthropic-ai/claude-code',
                  'codex': '@openai/codex',
                  'gemini-cli': '@google/gemini-cli',
                  'opencode': 'opencode-ai',
                  'openclaw': 'openclaw',
                  'hermes-agent': 'hermes-agent',
                  'qoder-cli': '@qoder-ai/qodercli',
                };
                const DOWNLOAD_URL: Record<string, string> = {
                  'env-docker': 'https://www.docker.com/products/docker-desktop/',
                  'claude-desktop': 'https://claude.com/download',
                };
                const npmPkg = NPM_PKG[r.tool_id];
                const downloadUrl = DOWNLOAD_URL[r.tool_id];
                return (
                <div key={r.tool_id} style={{display:'flex',justifyContent:'space-between',alignItems:'center',padding:'4px 0',color: r.installed ? '#4ade80' : '#f87171',fontSize:13}}>
                  <span>{r.tool_name}</span>
                  <span>
                    {r.installed ? t('detect.installed') : (
                      <span style={{display:'inline-flex',alignItems:'center',gap:8}}>
                        {npmPkg && (
                          <button disabled={isInstalling} onClick={async()=>{
                            setInstallingTool(r.tool_id);
                            try {
                              await invoke('install_npm_package', {pkg: npmPkg});
                              const results = await invoke('detect_tools_detail') as ToolDetectResult[];
                              setDetectResults(results);
                            } catch(e){alert(t('detect.installFail') + e);}
                            setInstallingTool(null);
                          }} style={{background:'#00f0ff',border:'none',color:'#000',padding:'3px 10px',borderRadius:4,cursor:isInstalling?'not-allowed':'pointer',fontSize:11,fontWeight:600,opacity:isInstalling?0.6:1}}>{isInstalling ? t('detect.installing') : t('detect.installBtn')}</button>
                        )}
                        {downloadUrl && (
                          <button onClick={async()=>{
                            try { const {open}=await import('@tauri-apps/plugin-shell'); await open(downloadUrl); } catch(_){window.open(downloadUrl);}
                          }} style={{background:'#a855f7',border:'none',color:'#fff',padding:'3px 10px',borderRadius:4,cursor:'pointer',fontSize:11,fontWeight:600}}>{t('detect.downloadInstall')}</button>
                        )}
                      </span>
                    )}
                  </span>
                </div>
              );})}
            </div>
          )}
          {/* 兜底：这5个工具如果 Rust 没返回，强制显示 */}
          {(() => {
            const idsInResults = new Set(detectResults.map(r => r.tool_id));
            const missingHardcoded = MISSING_TOOLS_CONFIG.filter(m => !idsInResults.has(m.id));
            if (missingHardcoded.length === 0) return null;
            return (
              <>
                <div style={{color:'#f59e0b',fontSize:12,marginTop:16,padding:'0 10%',textAlign:'left'}}>{t('detect.notFoundList')}</div>
                {missingHardcoded.map(m => {
                  const isInstalling = installingTool === m.id;
                  return (
                    <div key={m.id} style={{display:'flex',justifyContent:'space-between',alignItems:'center',padding:'4px 0',color:'#f87171',fontSize:13,width:'80%',margin:'0 auto'}}>
                      <span>{m.name}</span>
                      <span>
                        {m.type === 'download' ? (
                          <button onClick={async()=>{
                            try { const {open}=await import('@tauri-apps/plugin-shell'); await open(m.url); } catch(_){ window.open(m.url); }
                          }} style={{background:'#a855f7',border:'none',color:'#fff',padding:'3px 10px',borderRadius:4,cursor:'pointer',fontSize:11,fontWeight:600}}>{t('detect.downloadInstall')}</button>
                        ) : (
                          <button disabled={isInstalling} onClick={async()=>{
                            setInstallingTool(m.id);
                            try { await invoke('install_npm_package', {pkg: m.pkg || ''}); showToast('✅ 安装成功'); } catch(e: any){ showToast('❌ 安装失败: '+(e?.message||e)); }
                            setInstallingTool(null);
                          }} style={{background:'#00f0ff',border:'none',color:'#000',padding:'3px 10px',borderRadius:4,cursor:isInstalling?'not-allowed':'pointer',fontSize:11,fontWeight:600,opacity:isInstalling?0.6:1}}>
                            {isInstalling ? t('detect.installing') : t('detect.installBtn')}
                          </button>
                        )}
                      </span>
                    </div>
                  );
                })}
              </>
            );
          })()}
          {detectDone && (
            <div style={{textAlign:'center',marginTop:24}}>
              <div style={{color:'#4ade80',fontSize:16,marginBottom:12}}>{t('detect.complete')}</div>
              <button className="btn-detect" onClick={enterMain} style={{background:'linear-gradient(90deg,#00f0ff,#a855f7)',border:'none',color:'#000',padding:'10px 32px',borderRadius:6,cursor:'pointer',fontSize:14,fontWeight:600}}>{t('detect.next')}</button>
            </div>
          )}
        </div>
        <RiskNoticeModal
          open={riskNoticeOpen}
          onAgree={handleRiskAgree}
          onDisagree={() => { setRiskNoticeOpen(false); invoke('exit_app'); }}
          currentVersion={currentVersion}
        />
      </div>
    );
  }

  /* - 主界面(三栏布局) - */
  return (
    <div className="app">
      {/* 自动更新横幅：发现新版本时右上角浮出 */}
      {upd && !updDismissed && (
        <div style={{
          position: 'fixed', top: 52, right: 16, zIndex: 9999,
          background: '#141420', border: '1px solid #2dd4bf55', borderRadius: 10,
          padding: '12px 16px', display: 'flex', alignItems: 'center', gap: 12,
          boxShadow: '0 8px 28px rgba(0,0,0,0.45)', maxWidth: 360,
        }}>
          <span style={{ fontSize: 20 }}>🚀</span>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div style={{ color: '#e2e8f0', fontSize: 13, fontWeight: 600 }}>
              发现新版本 v{upd.version}
            </div>
            <div style={{ color: '#7c8598', fontSize: 11, marginTop: 2 }}>
              当前 v{upd.currentVersion} · 更新下载后自动重启
            </div>
          </div>
          <button
            onClick={installUpdate}
            disabled={updBusy}
            style={{
              background: updBusy ? '#2a3a44' : '#0d9488', color: '#fff', border: 'none',
              borderRadius: 7, padding: '7px 14px', fontSize: 12, fontWeight: 600,
              cursor: updBusy ? 'wait' : 'pointer', whiteSpace: 'nowrap',
            }}
          >{updBusy ? '下载安装中…' : '立即更新'}</button>
          {!updBusy && (
            <button
              onClick={() => setUpdDismissed(true)}
              style={{
                background: 'transparent', color: '#7c8598', border: 'none',
                fontSize: 12, cursor: 'pointer', padding: '7px 4px',
              }}
            >暂不</button>
          )}
        </div>
      )}
      {/* 顶部 Header 栏 */}
      <header className="app-header">
        <div className="header-left">
          {/* 6个工具标签 */}
          <span className="header-tool-tabs">
            {tools.map(tool => (
              <span key={tool.id}
                className={`header-tab${tool.id === activeTool ? ' active' : ''}`}
                onClick={() => { handleToolClick(tool.id); setActiveView('chat'); }}
                title={tool.name}
              >{TOOL_LOGOS[tool.id]}</span>
            ))}
          </span>
        </div>
        <div className="header-right">
          <span className="header-tool-name">
            <span style={{ marginLeft: 6, display: 'inline-flex', alignItems: 'center', position: 'relative' }}>
              {!curDetect ? (
                <span style={{ width: 8, height: 8, borderRadius: '50%', background: '#94a3b8', display: 'inline-block' }} title={t('detect.detecting')} />
              ) : curDetect.installed ? (
                <span style={{ width: 8, height: 8, borderRadius: '50%', background: '#4ade80', display: 'inline-block' }} title={t('detect.detected')} />
              ) : (
                <span
                  onClick={(e) => { e.stopPropagation(); setDotGuideOpen(v => !v); }}
                  style={{ width: 10, height: 10, borderRadius: '50%', background: '#f87171', display: 'inline-block', cursor: 'pointer', boxShadow: '0 0 0 3px rgba(248,113,113,0.25)' }}
                  title={t('detect.notInstalledHint')}
                />
              )}
              {dotGuideOpen && curDetect && !curDetect.installed && (
                <>
                  <div className="dot-guide-mask" onClick={() => setDotGuideOpen(false)} />
                  <div className="dot-guide-pop">
                    <div className="dgt-title">⚠ {curDetect.tool_name} {t('detect.notFoundSuffix')}</div>
                    <div className="dgt-reason">{t('detect.reasons')}</div>
                    <ul className="dgt-list">
                      <li>{t('detect.reason1')}</li>
                      <li>{t('detect.reason2')}</li>
                      <li>{t('detect.reason3')}</li>
                    </ul>
                    <div className="dgt-actions">
                      <button className="dgt-btn dgt-primary" onClick={recheckWithClear}>{t('detect.clearCache')}</button>
                      <button className="dgt-btn" onClick={() => { setDotGuideOpen(false); setActiveView('terminal-manager'); }}>{t('detect.terminalStart')}</button>
                      <button className="dgt-btn" onClick={() => { setDotGuideOpen(false); setActiveView('agent-management'); }}>一键安装</button>
                    </div>
                  </div>
                </>
              )}
            </span>
          </span>
        </div>
      </header>

      {/* 三栏布局 */}
      <div className="app-body">
        {/* 图标轨道 */}
        <div className={`icon-track${sidebarCollapsed ? ' collapsed' : ''}`} onClick={sidebarCollapsed ? () => setSidebarCollapsed(false) : undefined}>
          {/* 收起按钮 - 右上角小箭头 */}
          <div className="track-collapse-btn" onClick={() => setSidebarCollapsed(v => !v)} title={sidebarCollapsed ? t('detect.expandSidebar') : t('detect.collapseSidebar')}>
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
              {sidebarCollapsed ? <polyline points="9 18 15 12 9 6"/> : <polyline points="15 18 9 12 15 6"/>}
            </svg>
          </div>
          {SIDEBAR_GROUPS.map(group => (
            <div key={group.id} className="track-group">
              <div className="track-group-header" onClick={() => toggleSidebarGroup(group.id)}>
                <span className="track-group-label">{group.label}</span>
                <svg className={`track-arrow${sidebarGroupCollapsed[group.id] ? ' collapsed' : ''}`} width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><polyline points="6 9 12 15 18 9"/></svg>
              </div>
              {!sidebarGroupCollapsed[group.id] && (
                <div className="track-group-items">
                  {group.children.map(sub => {
                    const handleClick = async () => {
                      if (sub.id === 'free-quota') {
                        setFreeQuotaOpen(true);
                      } else if (sub.id === 'quick-config') {
                        setQcProviders(providers);
                        const init: Record<string, {api_key: string; base_url: string; model: string}> = {};
                        // 异步读取每个 provider 的默认模型名称
                        const models = await Promise.all(providers.map(p => 
                          invoke('get_provider_default_model', { providerId: p.id }) as Promise<string | null>
                        ));
                        providers.forEach((p, i) => { 
                          init[p.id] = { api_key: p.api_key || '', base_url: p.base_url || '', model: models[i] || '' };
                        });
                        setQcEditing(init);
                        setQuickConfigOpen(true);
                      } else if (sub.id === 'custom-config') {
                        setCustomConfigOpen(true);
                      } else if (sub.id === 'quick-switch') {
                        const sel: Record<string, string> = {};
                        tools.forEach(t => { sel[t.id] = t.active_provider_id || ''; });
                        setQsSelected(sel);
                        setQuickSwitchOpen(true);
                      } else if (sub.id === 'mcp') {
                        setMcpOpen(true);
                      } else if (sub.id === 'skills') {
                        setSkillsModalOpen(true);
                      } else if (sub.id === 'bundled-skills') {
                        setBundledSkillsOpen(true);
                      } else if (sub.id === 'install-tools') {
                        setActiveView('agent-management');
                      } else if (sub.id === 'data') {
                        setDataOpen(true);
                      } else if (sub.id === 'memory') {
                        setActiveView('memory');
                      } else if (sub.id === 'theme') {
                        setThemeOpen(true);
                      } else if (sub.id === 'check-update') {
                        checkVersion();
                      } else if (sub.id === 'changelog') {
                        setUpdateOpen(true);
                      } else if (sub.id === 'feedback') {
                        setFeedbackOpen(true);
                      } else if (sub.id === 'about') {
                        setAboutOpen(true);
                      } else if (sub.id === 'guide') {
                        setGuideOpen(true);
                      } else if (sub.id === 'clear-cache') {
                        setCacheCleanOpen(true);
                      } else if (sub.id === 'donate') {
                        setDonateOpen(true);
                      } else if (sub.id === 'new-chat') {
                        setActiveView('chat');
                        handleNewTab();
                      } else if (sub.id === 'recent') {
                        setActiveView('recent');
                      } else {
                        setActiveView(sub.id);
                      }
                    };
                    return (
                      <div key={sub.id}
                        className={`track-item${activeView === sub.id ? ' active' : ''}`}
                        onClick={handleClick}
                        title={sub.label}
                        style={{position: 'relative'}}
                      >
                        {sub.label}
                        {sub.id === 'check-update' && isUpdateAvailable && (
                          <span style={{
                            position: 'absolute', top: 4, right: 4,
                            width: 8, height: 8, borderRadius: '50%',
                            background: '#f87171', border: '2px solid var(--bg)'
                          }} />
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          ))}

          {/* 登录+版本号固定容器 */}
          <div className="track-login-area">
            <div
              onClick={() => user ? setUserProfileOpen(true) : setLoginOpen(true)}
              title={user ? `${t('detect.loggedIn')}${user.name}` : t('detect.loginToSite')}
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                width: 24,
                height: 24,
                borderRadius: '50%',
                border: '1px solid var(--border)',
                background: user ? 'linear-gradient(135deg, #00f0ff, #a855f7)' : 'rgba(0, 240, 255, 0.06)',
                cursor: 'pointer',
                fontSize: 11,
                color: user ? '#fff' : '#00f0ff',
                fontWeight: 600
              }}
            >{user ? user.name.charAt(0).toUpperCase() : '?'}</div>
            <div className="track-version" onClick={() => setUpdateOpen(true)} title="查看更新日志" style={{position:'relative', padding: '6px 4px 8px'}}>v{APP_VERSION}{isUpdateAvailable && (<span style={{position:'absolute',top:-2,right:-8,width:8,height:8,borderRadius:'50%',background:'#f87171'}} />)}</div>
          </div>
        </div>

        {/* ChatSidebar */}
        <div style={{display:'none'}}><ChatSidebar
          toolId={activeTool}
          activeView={activeView}
          onViewChange={setActiveView}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed(v => !v)}
          onOpenChangelog={() => setUpdateOpen(true)}
          onOpenProviders={() => setProviderModalOpen(true)}
          onOpenTheme={() => setThemeOpen(true)}
          onOpenDonate={() => setDonateOpen(true)}
          onCheckVersion={() => checkVersion()}
          onOpenQuickConfig={() => {
            setQcProviders(providers);
            const init: Record<string, {api_key: string; base_url: string; model: string}> = {};
            providers.forEach(p => { init[p.id] = { api_key: p.api_key || '', base_url: p.base_url || '', model: '' }; });
            setQcEditing(init);
            setQuickConfigOpen(true);
          }}
          onOpenQuickSwitch={() => {
            const sel: Record<string, string> = {};
            tools.forEach(t => { sel[t.id] = t.active_provider_id || ''; });
            setQsSelected(sel);
            setQuickSwitchOpen(true);
          }}
          onOpenMcp={() => setMcpOpen(true)}
          onOpenAudit={() => setAuditOpen(true)}
          onOpenUsage={() => window.dispatchEvent(new CustomEvent('genhub-open-ledger'))}
          onOpenAbout={() => setAboutOpen(true)}
        /></div>


        {/* 主内容区 */}
        <main className="main-content">
          {activeView === 'chat' && !realAgentMode && (
            <TabBar
              tabs={tabs}
              activeTabId={activeTabId}
              runningIds={runningTabs}
              sessions={sessions}
              onSwitch={handleSwitchTab}
              onClose={handleCloseTab}
              onNew={handleNewTab}
              onRename={handleRenameTab}
              onSelectSession={handleSelectSessionFromBar}
              onBundledSkillsOpen={() => setBundledSkillsOpen(true)}
              onDeleteActive={handleDeleteActiveTab}
            />
          )}
          {/* 所有聊天标签常驻挂载（切话题、切侧栏视图均不卸载）：多会话多任务并行，流式监听不断 */}
          <div className={`chat-panes-host${(activeView === 'chat' && !realAgentMode) ? '' : ' host-hidden'}`}>
              {tabs.filter(t => t.kind !== 'preview').map(tab => {
                const tabSession = sessions.find((s: any) => s.id === tab.sessionId)
                  || (tab.sessionId && tab.sessionId === currentSession?.id ? currentSession : null);
                const isActive = tab.id === activeTabId && activeTab?.kind !== 'preview';
                return (
                  <div key={tab.id} className={`chat-tab-pane${isActive ? ' active' : ''}`}>
                    <ErrorBoundary>
                      <ChatMain
                        key={`${activeTool}:${tab.id}:${tab.sessionId}`}
                        toolId={activeTool}
                        session={tabSession}
                        sessions={sessions}
                        isActive={isActive}
                        onFocusTab={() => setActiveTabId(tab.id)}
                        onLoadingChange={(running: boolean) => setRunningTabs(prev => prev[tab.id] === running ? prev : { ...prev, [tab.id]: running })}
                        onSessionChange={(s: any) => handleChatSessionChange(tab.id, s)}
                        onNewSession={() => { handleNewTab(); }}
                        onToast={showToast}
                        activeView={activeView}
                        onViewChange={setActiveView}
                        onBundledSkillsOpen={() => setBundledSkillsOpen(true)}
                        user={user}
                        onLogin={() => setLoginOpen(true)}
                        onLogout={handleLogout}
                        onOpenQuickSwitch={() => { setQuickSwitchOpen(true); setActiveView('chat'); }}
                        onRequestRealAgent={handleRequestRealAgent}
                        onPreviewMessage={(m: any) => { setPreviewMsg(m); setRightTab('preview'); setRightOpen(true); }}
                      />
                    </ErrorBoundary>
                  </div>
                );
              })}
              {activeTab?.kind === 'preview' && (
                <PreviewTab url={activeTab.url || 'http://localhost:5173'} onUrlChange={(u) => updateTabUrl(activeTab.id, u)} />
              )}
          </div>
          {activeView === 'chat' && realAgentMode && <ErrorBoundary><AgentChatView toolId={realAgentId || activeTool} toolName={cur?.name} onToast={showToast} onBack={() => { setRealAgentMode(false); setRealAgentMsg(''); }} user={user} initialMessage={realAgentMsg} /></ErrorBoundary>}
          {activeView === 'providers' && curDetect?.installed && (
            <div className="providers-panel">
              <div className="panel-top">
                <div style={{display:'flex',alignItems:'center',gap:10,flex:1}}>
                  {TOOL_LOGOS[activeTool]}
                  <h2 className="panel-title">{cur?.name} - {t('switch.provider')}</h2>
                </div>
                <button className="panel-close-btn" onClick={() => setActiveView('chat')} title={t('common.close')}>✕</button>
                {activeP && <span className="current-tag"><span style={{marginRight:6}}>{PROVIDER_LOGOS[activeP.id] || activeP.icon}</span>{activeP.name}</span>}
              </div>
              <div className="p-grid">
                {domProvs.map(p => {
                  const isActive = p.id === activePid;
                  const hasKey = !!p.api_key;
                  const brand = PROVIDER_BRAND[p.id];
                  return (
                    <div key={p.id} className={`p-card ${isActive ? 'active' : ''} ${!hasKey ? 'no-key' : ''}`}
                      style={brand ? { borderTop: `3px solid ${brand.bg}` } : undefined}
                    >
                      <span className="p-icon">{PROVIDER_LOGOS[p.id] || p.icon}</span>
                      <div className="p-info">
                        <div className="p-name">{p.name}</div>
                        <div className="p-url">{p.base_url}</div>
                        <div className="p-key-line">
                          {hasKey ? <span className="key-ok">{t('switch.configured')}</span> : <span className="key-no">{t('switch.notConfigured')}</span>}
                        </div>
                      </div>
                      <div className="p-actions">
                        {isActive ? <span className="btn-active-badge">{t('switch.active')}</span> : <button className="btn-switch" onClick={() => doSwitch(p.id)} disabled={switching !== null}>{t('switch.btn')}</button>}
                        <button className="btn-mini" onClick={() => { setKeyFor(p.id); setKeyVal(p.api_key || ''); }}>🔑</button>
                        {p.category !== 'domestic' && <button className="btn-mini" onClick={() => delProv(p.id)}>🗑</button>}
                      </div>
                    </div>
                  );
                })}
              </div>
              <div className="panel-tip">💡 切换后配置自动写入 <b>{cur?.name}</b> 的配置文件。</div>
            </div>
          )}
          {activeView === 'providers' && curDetect && !curDetect.installed && (
            <div className="not-installed-banner">
              <div className="nib-left">
                {TOOL_LOGOS[curDetect.tool_id]}
                <div>
                  <div className="nib-title">{curDetect.tool_name} {t('switch.notInstalled')}</div>
                  <div className="nib-detail">{t('switch.configDir')}{curDetect.config_dir}</div>
                </div>
              </div>
              <button className="btn-accent" onClick={() => { setDownloadToolId(curDetect.tool_id); setDownloadOpen(true); }}>前往下载 →</button>
            </div>
          )}
          {activeView === 'terminal' && <Terminal toolId={activeTool} toolName={cur?.name || activeTool} onClose={() => setActiveView('chat')} />}
          {activeView === 'skills' && <Suspense fallback={<div style={{padding:40,color:'var(--text3)',textAlign:'center'}}>加载中...</div>}><SkillsPanel toolId={activeTool} onClose={() => setActiveView('chat')} onToast={showToast} /></Suspense>}
          {activeView === 'sessions' && <Suspense fallback={<div style={{padding:40,color:'var(--text3)',textAlign:'center'}}>加载中...</div>}><SessionTimeline onClose={() => setActiveView('chat')} /></Suspense>}
          {activeView === 'capabilities' && <Suspense fallback={<div style={{padding:40,color:'var(--text3)',textAlign:'center'}}>加载中...</div>}><CapabilityPanel onClose={() => setActiveView('chat')} /></Suspense>}

          {activeView === 'memory' && (
            <div className="overlay" onClick={() => setActiveView('chat')}>
              <MemoryPanel toolId={activeTool} onClose={() => setActiveView('chat')} />
            </div>
          )}
          {activeView === 'sandbox' && <SandboxPanel onClose={() => setActiveView('chat')} />}
          {activeView === 'agent-management' && <Suspense fallback={<div style={{padding:40,color:'var(--text3)',textAlign:'center'}}>加载中...</div>}><AgentManager onToast={showToast} onClose={() => setActiveView('chat')} /></Suspense>}
          {activeView === 'terminal-manager' && <TerminalManager />}
          {activeView === 'cron' && <CronPanel toolId={activeTool} onClose={() => setActiveView('chat')} />}
          {activeView === 'orchestrator' && <Suspense fallback={<div style={{padding:40,color:'var(--text3)',textAlign:'center'}}>加载中...</div>}><OrchestratorPanel onClose={() => setActiveView('chat')} onToast={showToast} /></Suspense>}
          {activeView === 'taskchain' && <TaskChain nodes={traceNodes} sessionId={currentSession?.id} onClose={() => setActiveView('chat')} />}
          {activeView === 'recent' && (
            <div style={{padding:24,maxWidth:700,margin:'0 auto',width:'100%'}}>
              <h3 style={{fontSize:16,fontWeight:600,color:'var(--text)',marginBottom:16}}>📋 历史对话</h3>
              {sessions.length === 0 ? (
                <div style={{textAlign:'center',padding:40,color:'var(--text-dim)',fontSize:14}}>暂无对话记录</div>
              ) : (
                <div style={{display:'flex',flexDirection:'column',gap:8}}>
                  {sessions.map((s: any) => (
                    <div key={s.id}
                      style={{
                        display:'flex',alignItems:'center',justifyContent:'space-between',
                        padding:'12px 16px',borderRadius:8,
                        background: currentSession?.id === s.id ? 'var(--accent-bg)' : 'var(--card)',
                        border: currentSession?.id === s.id ? '1px solid var(--accent)' : '1px solid var(--border)',
                        cursor:'pointer',transition:'all 0.15s'
                      }}
                      onClick={() => { setCurrentSession(s); setActiveView('chat'); }}
                    >
                      <div style={{flex:1,minWidth:0}}>
                        <div style={{fontSize:13,color:'var(--text)',fontWeight:500,overflow:'hidden',textOverflow:'ellipsis',whiteSpace:'nowrap'}}>
                          {s.title || '新对话'}
                        </div>
                        <div style={{fontSize:11,color:'var(--text-dim)',marginTop:2}}>
                          {s.message_count ? `${s.message_count} 条消息` : '空对话'} · {s.updated_at ? new Date(Number(s.updated_at)*1000).toLocaleString('zh-CN') : ''}
                        </div>
                      </div>
                      <div style={{display:'flex',gap:6,marginLeft:12}}>
                        <button title="重命名" onClick={e => { e.stopPropagation(); const t = prompt('新名称', s.title||''); if(t!==null) handleRenameSession(s.id, t); }} style={{background:'none',border:'none',cursor:'pointer',color:'var(--text-dim)',fontSize:14,padding:'2px 6px',borderRadius:4}}>✏️</button>
                        <button title="删除" onClick={e => { e.stopPropagation(); if(confirm('确认删除此对话？')) handleDeleteSession(s.id); }} style={{background:'none',border:'none',cursor:'pointer',color:'var(--text-dim)',fontSize:14,padding:'2px 6px',borderRadius:4}}>🗑️</button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
          {activeView === 'settings' && (
            <div style={{padding:24,textAlign:'center'}}>
              <div style={{fontSize:48,marginBottom:12}}>⚙️</div>
              <p style={{fontSize:14}}>{t('sidebar.settings')}</p>
            </div>
          )}
          {activeView === 'about' && (
            <div style={{padding:24,textAlign:'center'}}>
              <img src="/logos/codexhub-logo.png" alt="GenHub" style={{width:64,height:64,marginBottom:12}} />
              <h4>GenHub</h4>
              <p style={{fontSize:13,color:'var(--text2)',marginTop:4}}>版本 v{APP_VERSION}</p>
              <p style={{fontSize:11,color:'var(--text3)',marginTop:8}}>AI CLI 工具统一配置管理器</p>
            </div>
          )}
        </main>

        {/* 右侧栏：概述 / 预览 + 收起 */}
        <RightSidebar
          open={rightOpen}
          onToggle={() => setRightOpen(v => !v)}
          tab={rightTab}
          onTabChange={setRightTab}
          sessionId={currentSession?.id || ''}
          toolName={cur?.name || ''}
          toolLogo={TOOL_LOGOS[activeTool] || null}
          providerName={activeP?.name || ''}
          providerConfigured={!!activeP?.api_key}
          providerNote={curDetect?.config_dir}
          sessionTitle={currentSession?.title || ''}
          sessionMessageCount={currentSession?.message_count || 0}
          sessionUpdatedAt={currentSession?.updated_at || 0}
          sessionPreview={currentSession?.preview || ''}
          capabilities={TOOL_MENUS[activeTool] || []}
          previewMessage={previewMsg}
        />
      </div>

      {/* ═══ 弹窗 ═══ */}

      {/* API Key 弹窗 */}
      {keyFor && (
        <div className="overlay" onClick={() => setKeyFor(null)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>🔑 配置 API Key</h3>
            <p><span style={{marginRight:6,display:'inline-flex',alignItems:'center'}}>{PROVIDER_LOGOS[keyFor] || providers.find(p => p.id === keyFor)?.icon}</span> {providers.find(p => p.id === keyFor)?.name}</p>
            <div className="key-input-wrap" onContextMenu={e => e.preventDefault()}>
              <input type={showKey ? 'text' : 'password'} placeholder="输入 API Key..." value={keyVal}
                onChange={e => { setKeyVal(e.target.value); }} autoFocus
                style={{padding:'9px 12px',background:'var(--card)',border:'1px solid var(--border)',
                  borderRadius:'6px',color:'var(--text)',fontSize:'13px',outline:'none',flex:1}}
                onKeyDown={e => e.key === 'Enter' && saveKey(keyFor)}
              />
              <button className="key-toggle-btn" onClick={() => setShowKey(!showKey)}
                title={showKey ? '隐藏' : '显示'}>{showKey ? '👁' : '👁‍🗨'}</button>
            </div>
            <div className={`key-hint ${getKeyHint(keyFor, keyVal).type}`}>{getKeyHint(keyFor, keyVal).text}</div>
            <div className="modal-btns">
              <button className="btn-sm" onClick={() => setKeyFor(null)}>{t('common.cancel')}</button>
              <button className="btn-accent" onClick={() => saveKey(keyFor)}>保存并切换</button>
            </div>
          </div>
        </div>
      )}

      {/* 登录/注册弹窗 */}
      {loginOpen && (
        <div className="overlay" onClick={() => { setLoginOpen(false); setLoginError(''); }}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth: 360}}>
            <h3>🔐 {loginTab === 'login' ? '登录' : '注册'} GenHub 账户</h3>
            <p style={{fontSize: 12, color: 'var(--text2)', marginBottom: 16}}>
              {loginTab === 'login' ? '使用 GenHub 平台账号登录' : '注册 GenHub 平台账号'}
            </p>

            {/* Tab 切换 */}
            <div style={{display:'flex', gap:8, marginBottom:16}}>
              <button
                style={{flex:1, padding:'8px 0', borderRadius:6, border:'1px solid var(--border)', background: loginTab==='login' ? 'var(--cyan-bg)' : 'transparent', color: loginTab==='login' ? 'var(--cyan)' : 'var(--text2)', cursor:'pointer', fontSize:13}}
                onClick={() => { setLoginTab('login'); setLoginError(''); }}
              >登录</button>
              <button
                style={{flex:1, padding:'8px 0', borderRadius:6, border:'1px solid var(--border)', background: loginTab==='register' ? 'var(--cyan-bg)' : 'transparent', color: loginTab==='register' ? 'var(--cyan)' : 'var(--text2)', cursor:'pointer', fontSize:13}}
                onClick={() => { setLoginTab('register'); setLoginError(''); }}
              >注册</button>
            </div>

            {loginTab === 'login' ? (
              <>
                <div className="field">
                  <label>用户名 / 邮箱</label>
                  <input
                    type="text"
                    placeholder="输入用户名或邮箱"
                    value={loginForm.username}
                    onChange={e => setLoginForm({...loginForm, username: e.target.value})}
                    autoFocus
                    style={inp}
                  />
                </div>
                <div className="field" style={{marginTop: 12}}>
                  <label>密码</label>
                  <input
                    type="password"
                    placeholder="输入密码"
                    value={loginForm.password}
                    onChange={e => setLoginForm({...loginForm, password: e.target.value})}
                    onKeyDown={e => e.key === 'Enter' && handleLogin()}
                    style={inp}
                  />
                </div>
              </>
            ) : (
              <>
                <div className="field">
                  <label>用户名</label>
                  <input type="text" placeholder="3位以上" value={registerForm.username} onChange={e => setRegisterForm({...registerForm, username: e.target.value})} style={inp} />
                </div>
                <div className="field" style={{marginTop: 10}}>
                  <label>邮箱</label>
                  <input type="email" placeholder="用于找回密码" value={registerForm.email} onChange={e => setRegisterForm({...registerForm, email: e.target.value})} style={inp} />
                </div>
                <div className="field" style={{marginTop: 10}}>
                  <label>密码</label>
                  <input type="password" placeholder="6位以上" value={registerForm.password} onChange={e => setRegisterForm({...registerForm, password: e.target.value})} onKeyDown={e => e.key === 'Enter' && handleRegister()} style={inp} />
                </div>
              </>
            )}

            {loginError && (
              <p style={{color:'#ff6b6b', fontSize:12, marginTop:10}}>{loginError}</p>
            )}

            <div className="modal-btns" style={{marginTop: 20}}>
              <button className="btn-sm" onClick={() => { setLoginOpen(false); setLoginError(''); }}>{t('common.cancel')}</button>
              <button
                className="btn-accent"
                onClick={loginTab === 'login' ? handleLogin : handleRegister}
                disabled={loginLoading || (loginTab === 'login' ? (!loginForm.username || !loginForm.password) : (!registerForm.username || !registerForm.email || !registerForm.password))}
              >
                {loginLoading ? '处理中...' : (loginTab === 'login' ? '登录' : '注册')}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 用户信息弹窗 */}
      {userProfileOpen && user && (
        <div className="overlay" onClick={() => setUserProfileOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth: 320}}>
            <h3>👤 账户信息</h3>
            <div style={{display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 12, margin: '20px 0'}}>
              <span style={{
                width: 64, height: 64, borderRadius: '50%',
                background: 'linear-gradient(135deg, #00f0ff, #a855f7)',
                display: 'flex', alignItems: 'center', justifyContent: 'center',
                fontSize: 28, color: '#fff', fontWeight: 700,
                border: '2px solid var(--accent)'
              }}>{user.name.charAt(0).toUpperCase()}</span>
              <div style={{fontSize: 16, fontWeight: 600, color: 'var(--text)'}}>{user.name}</div>
              <div style={{fontSize: 12, color: 'var(--text2)'}}>ID: {user.id}</div>
            </div>
            <div style={{borderTop: '1px solid var(--border)', paddingTop: 16, marginTop: 8}}>
              <div style={{fontSize: 12, color: 'var(--text2)', textAlign: 'center', marginBottom: 16}}>
                GenHub 平台账号登录<br/>
                注册后会话记录保存
              </div>
              <button
                className="btn-sm"
                onClick={() => { handleLogout(); setUserProfileOpen(false); }}
                style={{width: '100%', borderColor: '#f87171', color: '#f87171'}}
              >
                退出登录
              </button>
            </div>
            <div className="modal-btns" style={{marginTop: 12}}>
              <button className="btn-accent" onClick={() => setUserProfileOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 免费额度（CC0-1.0 永久免费 LLM API 清单 + 一键导入） */}
      {freeQuotaOpen && (
        <FreeQuotaPanel
          providers={providers}
          freePriority={freePriority}
          onPriorityChange={handleFreePriority}
          onClose={() => setFreeQuotaOpen(false)}
          onImported={loadData}
          onToast={showToast}
        />
      )}

      {/* 添加供应商弹窗 */}
      {addOpen && (
        <div className="overlay" onClick={() => setAddOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>➕ 添加供应商</h3>
            <div className="field"><label>ID</label><input placeholder="my-provider" value={newP.id} onChange={e => setNewP({...newP,id:e.target.value})}/></div>
            <div className="field"><label>名称</label><input placeholder="我的模型" value={newP.name} onChange={e => setNewP({...newP,name:e.target.value})}/></div>
            <div className="field"><label>Base URL</label><input placeholder="https://api.example.com/v1" value={newP.base_url} onChange={e => setNewP({...newP,base_url:e.target.value})}/></div>
            <div className="field"><label>图标 emoji</label><input placeholder="🟢" value={newP.icon} onChange={e => setNewP({...newP,icon:e.target.value})}/></div>
            <div className="field">
              <label>分类</label>
              <select value={newP.category} onChange={e => setNewP({...newP,category:e.target.value})}>
                <option value="domestic">{t('modal.providerCatDomestic')}</option>
                <option value="overseas">{t('modal.providerCatOverseas')}</option>
                <option value="relay">{t('modal.providerCatRelay')}</option>
                <option value="official">{t('modal.providerCatOfficial')}</option>
              </select>
            </div>
            <div className="modal-btns">
              <button className="btn-sm" onClick={() => setAddOpen(false)}>{t('common.cancel')}</button>
              <button className="btn-accent" onClick={addProv}>添加</button>
            </div>
          </div>
        </div>
      )}

      {/* 内置下载页弹窗 */}
      {downloadOpen && (() => {
        const item = DOWNLOAD_ITEMS.find(d => d.id === downloadToolId) || DOWNLOAD_ITEMS[0];
        return (
          <div className="overlay" onClick={() => setDownloadOpen(false)}>
            <div className="modal-box modal-lg" onClick={e => e.stopPropagation()}>
              <h3>📥 下载安装 - {item.name}</h3>
              <div style={{display:'flex',gap:16,alignItems:'center',marginBottom:16,padding:'12px',background:'var(--card)',borderRadius:8,border:'1px solid var(--border)'}}>
                <div style={{fontSize:36}}>{TOOL_LOGOS[item.id] || '📦'}</div>
                <div>
                  <div style={{fontWeight:700,fontSize:15,color:'var(--text)'}}>{item.name}</div>
                  <div style={{fontSize:12,color:'var(--text-dim)',marginTop:2}}>{item.desc}</div>
                </div>
              </div>

              {/* 安装方式 */}
              <div style={{marginBottom:14}}>
                <div style={{fontSize:13,fontWeight:600,color:'var(--text)',marginBottom:8}}>📌 推荐安装方式(npm)</div>
                <div style={{display:'flex',gap:8}}>
                  <code style={{flex:1,padding:'10px 12px',background:'#0d1117',border:'1px solid #30363d',borderRadius:6,color:'#58a6ff',fontSize:12,fontFamily:'Consolas,monospace',userSelect:'all'}}>{item.installCmd}</code>
                  <button className="btn-accent" style={{padding:'8px 16px'}} onClick={() => {
                    navigator.clipboard.writeText(item.installCmd);
                    showToast(t('common.copied'));
                  }}>复制</button>
                </div>
              </div>

              {/* 官方链接 */}
              <div style={{marginBottom:14}}>
                <div style={{fontSize:13,fontWeight:600,color:'var(--text)',marginBottom:8}}>🔗 官方资源</div>
                <a href={item.url} target="_blank" rel="noopener noreferrer" style={{display:'block',padding:'8px 12px',background:'var(--card)',border:'1px solid var(--border)',borderRadius:6,color:'var(--accent)',textDecoration:'none',fontSize:13}}>
                  📄 {item.name} 官方文档/下载页 →
                </a>
              </div>

              {/* 其他工具快捷入口 */}
              <div style={{marginBottom:14}}>
                <div style={{fontSize:13,fontWeight:600,color:'var(--text)',marginBottom:8}}>📦 其他工具</div>
                <div style={{display:'grid',gridTemplateColumns:'1fr 1fr',gap:6}}>
                  {DOWNLOAD_ITEMS.filter(d => d.id !== downloadToolId).map(d => (
                    <button key={d.id} className="btn-sm" style={{justifyContent:'flex-start',padding:'6px 10px'}} onClick={() => setDownloadToolId(d.id)}>
                      <span style={{marginRight:6}}>{TOOL_LOGOS[d.id] || '📦'}</span> {d.name}
                    </button>
                  ))}
                </div>
              </div>

              <div className="modal-btns">
                <button className="btn-accent" onClick={() => setDownloadOpen(false)}>{t('common.close')}</button>
              </div>
            </div>
          </div>
        );
      })()}

      {/* 风险提示弹窗 */}
      <RiskNoticeModal
        open={riskNoticeOpen}
        onAgree={handleRiskAgree}
        onDisagree={() => {
          setRiskNoticeOpen(false);
          invoke('exit_app');
        }}
        currentVersion={currentVersion}
      />

      {/* 关于弹窗 */}
      {aboutOpen && (
        <div className="overlay" onClick={() => {
          setAboutOpen(false);
          // 如果未同意风险提示，重新打开
          if (!localStorage.getItem('codexhub-risk-agreed')) {
            setRiskNoticeOpen(true);
          }
        }}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:480,maxHeight:'85vh',overflowY:'auto'}}>
            <h3>ℹ️ 关于 GenHub</h3>
            <div style={{textAlign:'center',margin:'16px 0 12px'}}>
              <img src="/icon.png" alt="" style={{width:56,height:56}} />
              <div style={{fontSize:'20px',fontWeight:700,color:'var(--accent)',marginTop:'8px'}}>GenHub</div>
              <div style={{color:'var(--text2)',fontSize:'12px',marginTop:'4px'}}>版本 {currentVersion}</div>
            </div>
            <div style={{fontSize:'13px',color:'var(--text2)',lineHeight:'1.7',marginBottom:'12px',textAlign:'center'}}>
              AI CLI 工具统一配置管理器，支持 6 款主流 AI 编程助手
            </div>
            {/* Tab 切换 */}
            <div style={{display:'flex',gap:0,marginBottom:14,borderBottom:'1px solid var(--border)'}}>
              <button className={`btn-sm ${aboutTab==='project' ? 'btn-accent' : ''}`} style={{flex:1,borderBottomLeftRadius:0,borderBottomRightRadius:0,borderBottom:'none',borderRadius:0}} onClick={() => setAboutTab('project')}>📋 项目信息</button>
              <button className={`btn-sm ${aboutTab==='disclaimer' ? 'btn-accent' : ''}`} style={{flex:1,borderBottomLeftRadius:0,borderBottomRightRadius:0,borderBottom:'none',borderRadius:0}} onClick={() => setAboutTab('disclaimer')}>⚖️ 免责声明</button>
            </div>
            {/* 项目信息 Tab */}
            {aboutTab === 'project' && (
            <div style={{borderTop:'1px solid var(--border)',paddingTop:'14px',fontSize:'12px',color:'var(--text2)'}}>
              <div style={{fontWeight:600,color:'var(--text)',marginBottom:8}}>🏢 团队</div>
              <div style={{marginLeft:8,marginBottom:12}}>安宁亚蓝信息技术有限公司</div>
              
              <div style={{fontWeight:600,color:'var(--text)',marginBottom:8}}>💻 开发环境</div>
              <div style={{marginLeft:8,marginBottom:12,lineHeight:1.6}}>
                <div>• 用 Rust + TypeScript 代码开发</div>
                <div>• 用 pnpm tauri build 构建</div>
                <div>• 不依赖任何 AI 编程助手</div>
              </div>
              
              <div style={{fontWeight:600,color:'var(--text)',marginBottom:8}}>🛠️ 技术栈</div>
              <div style={{marginLeft:8,marginBottom:12,lineHeight:1.6}}>
                <div>• 前端：React 19 + TypeScript + Vite</div>
                <div>• 后端：Rust + Tauri v2</div>
                <div>• 数据库：SQLite</div>
              </div>
              
              <div style={{fontWeight:600,color:'var(--text)',marginBottom:8}}>📄 开源协议</div>
              <div style={{marginLeft:8,marginBottom:12}}>MIT（即将开源）</div>
              
              <div style={{fontWeight:600,color:'var(--text)',marginBottom:8}}>🔗 联系方式</div>
              <div style={{marginLeft:8,marginBottom:8,lineHeight:1.6}}>
                <div>官网：<span style={{color:'var(--accent)',cursor:'pointer',textDecoration:'underline'}} onClick={() => window.open('https://agent.eake.cn/codexhub-cn/', '_blank')}>agent.eake.cn/codexhub-cn</span></div>
                <div>邮箱：<span style={{color:'var(--accent)',cursor:'pointer',textDecoration:'underline'}} onClick={() => window.open('mailto:eakecn@qq.com', '_blank')}>eakecn@qq.com</span></div>
              </div>
            </div>
            )}
            {/* 免责声明 Tab */}
            {aboutTab === 'disclaimer' && (
            <div style={{borderTop:'1px solid var(--border)',paddingTop:'14px',fontSize:'12px',color:'var(--text2)',lineHeight:1.7}}>
              <div style={{background:'var(--card)',border:'1px solid var(--border)',borderRadius:8,padding:'12px 14px',marginBottom:12}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:13}}>⚖️ 免责声明</div>
                <div style={{color:'var(--text2)',lineHeight:1.8}}>
                  <p style={{margin:'0 0 10px 0'}}>欢迎使用 <strong style={{color:'var(--text)'}}>GenHub</strong>（以下简称"本软件"）。在使用本软件前，请仔细阅读以下条款。继续使用即视为您已理解并同意本声明全部内容。</p>
                  
                  <p style={{margin:'0 0 8px 0',fontWeight:600,color:'var(--text)'}}>一、本软件性质</p>
                  <p style={{margin:'0 0 10px 0'}}>本软件是一款<strong>开源、免费</strong>的 AI CLI 工具统一配置管理器，仅提供本地化的 API Key 配置管理和工具切换功能，本身<strong style={{color:'#e74c3c'}}>不提供、不分发、不托管</strong>任何 AI 模型服务，也不存储、上传您的任何账号凭证。</p>
                  
                  <p style={{margin:'0 0 8px 0',fontWeight:600,color:'var(--text)'}}>二、第三方服务免责</p>
                  <p style={{margin:'0 0 10px 0'}}>本软件通过 API 调用第三方 AI 服务（Claude / Codex / Gemini / OpenClaw 等）。您通过本软件访问的第三方服务产生的一切后果（包括但不限于：内容生成、数据传输、费用支出、服务中断、账号风险等）均由您与第三方服务提供方自行承担，<strong>本软件及其开发者不承担任何责任</strong>。</p>
                  
                  <p style={{margin:'0 0 8px 0',fontWeight:600,color:'var(--text)'}}>三、AI 生成内容免责</p>
                  <p style={{margin:'0 0 10px 0'}}>本软件仅作为交互界面，<strong>所有 AI 生成内容均由第三方模型返回</strong>，不代表本软件开发者立场。本软件不对 AI 生成内容的<strong>准确性、合法性、完整性、安全性</strong>作任何承诺或担保。</p>
                  
                  <p style={{margin:'0 0 8px 0',fontWeight:600,color:'var(--text)'}}>四、API Key 与数据安全</p>
                  <p style={{margin:'0 0 10px 0'}}>您的 API Key<strong>仅保存在本地设备</strong>（SQLite 数据库 / 配置文件），开发者<strong>无任何途径获取</strong>。请妥善保管您的设备与 API Key，因设备丢失、密钥泄露导致的一切损失由您自行承担。</p>
                  
                  <p style={{margin:'0 0 8px 0',fontWeight:600,color:'var(--text)'}}>五、合规使用</p>
                  <p style={{margin:'0 0 10px 0'}}>您应遵守所在国家/地区的法律法规以及第三方服务的用户协议。<strong>禁止</strong>将本软件用于任何违法违规活动。如因违规使用导致的一切法律后果，由您自行承担。</p>
                  
                  <p style={{margin:'0 0 8px 0',fontWeight:600,color:'var(--text)'}}>六、协议变更</p>
                  <p style={{margin:'0 0 10px 0'}}>本免责声明可能随软件版本更新而修订，请以最新版本为准。</p>
                  
                  <p style={{margin:'12px 0 0 0',padding:'8px 10px',background:'var(--bg)',borderRadius:6,fontSize:11,color:'var(--text-dim)'}}>📅 最后更新：{APP_VERSION_BUILD_DATE} · 版本 v{APP_VERSION}</p>
                </div>
              </div>
            </div>
            )}
            {/* 底部版本与公司信息 */}
            <div style={{marginTop:16,textAlign:'center',fontSize:11,color:'var(--text-dim)',lineHeight:1.8}}>
              <div>版本 v{APP_VERSION} · 更新日期 {APP_VERSION_BUILD_DATE}</div>
              <div>亚蓝信息技术有限公司</div>
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => {
                setAboutOpen(false);
                // 如果未同意风险提示，重新打开
                if (!localStorage.getItem('codexhub-risk-agreed')) {
                  setRiskNoticeOpen(true);
                }
              }}>知道了</button>
            </div>
          </div>
        </div>
      )}

      {/* 📖 使用说明弹窗 */}
      {guideOpen && (
        <div className="overlay" onClick={() => setGuideOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:580,maxHeight:'80vh',overflowY:'auto'}}>
            <h3>📖 使用说明</h3>
            <div style={{display:'flex',flexDirection:'column',gap:16,margin:'12px 0',fontSize:13,color:'var(--text)',lineHeight:1.7}}>

              {/* 步骤1 */}
              <div style={{border:'1px solid var(--border)',borderRadius:10,padding:'14px 16px',background:'var(--card)'}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:14}}>STEP 1 · 下载安装</div>
                <div>① 下载 GenHub 安装包（exe 或 msi）</div>
                <div>② 双击运行，按提示完成安装</div>
                <div>③ 首次启动会检测是否已安装 6 款 CLI 工具</div>
              </div>

              {/* 步骤2 */}
              <div style={{border:'1px solid var(--border)',borderRadius:10,padding:'14px 16px',background:'var(--card)'}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:14}}>STEP 2 · 安装 AI 工具</div>
                <div>如果工具未安装，点击左侧「工具」→「一键安装」</div>
                <div>支持 Claude Code / Codex / Gemini CLI / Hermes Agent / OpenClaw / OpenCode</div>
                <div>安装完成后自动识别，无需手动配置 PATH</div>
              </div>

              {/* 步骤3 */}
              <div style={{border:'1px solid var(--border)',borderRadius:10,padding:'14px 16px',background:'var(--card)'}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:14}}>STEP 3 · 配置 API Key</div>
                <div>① 点击左侧「模型」→「一键配置」</div>
                <div>② 选择一个 Provider（如 火山引擎 / NVIDIA / 硅基流动）</div>
                <div>③ 填入对应的 API Key 和 Base URL，点击保存</div>
                <div style={{marginTop:6,color:'var(--text-dim)',fontSize:12}}>💡 可同时配置多个 Provider，切换无忧</div>
              </div>

              {/* 步骤4 */}
              <div style={{border:'1px solid var(--border)',borderRadius:10,padding:'14px 16px',background:'var(--card)'}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:14}}>STEP 4 · 开始对话</div>
                <div>① 点击左下角图标切换到想用的 AI 工具</div>
                <div>② 点击「新建对话」，在主聊天区输入问题</div>
                <div>③ AI 通过配置的 Provider API 响应，答案实时流式返回</div>
              </div>

              {/* 步骤5 */}
              <div style={{border:'1px solid var(--border)',borderRadius:10,padding:'14px 16px',background:'var(--card)'}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:14}}>STEP 5 · 切换模型</div>
                <div>① 点击「模型」→「一键切换」</div>
                <div>② 为每个工具单独指定使用的 Provider</div>
                <div>③ 保存后立即生效，无需重启工具</div>
              </div>

              {/* 步骤6 */}
              <div style={{border:'1px solid var(--border)',borderRadius:10,padding:'14px 16px',background:'var(--card)'}}>
                <div style={{fontWeight:700,color:'var(--accent)',marginBottom:8,fontSize:14}}>进阶功能</div>
                <div>🧠 <b>{t('sidebar.memory')}</b> — 持久化聊天历史，支持重命名/删除</div>
                <div>🛠️ <b>{t('sidebar.skills')}</b> — 安装扩展技能，增强 AI 能力</div>
                <div>🔧 <b>{t('sidebar.mcp')}</b> — 管理 Model Context Protocol 服务器</div>
                <div>💻 <b>{t('sidebar.terminalManager')}</b> — 内嵌多工具命令行窗口</div>
              </div>

              {/* 底部提示 */}
              <div style={{textAlign:'center',color:'var(--text-dim)',fontSize:12,marginTop:4,padding:'8px 0',borderTop:'1px solid var(--border)'}}>
                遇到问题？点击左侧「反馈」告诉我们 · <span style={{color:'var(--accent)',cursor:'pointer'}} onClick={() => { setGuideOpen(false); setFeedbackOpen(true); }}>意见反馈</span>
              </div>
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => setGuideOpen(false)}>我知道了</button>
            </div>
          </div>
        </div>
      )}

      {/* 💝 赞助我们弹窗 */}
      {donateOpen && (
        <div className="overlay" onClick={() => setDonateOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>💝 赞助我们</h3>
            <div style={{textAlign:'center',margin:'16px 0',fontSize:'13px',color:'var(--text-dim)',lineHeight:'1.8'}}>
              <div>如果 GenHub 对你有帮助,</div>
              <div>欢迎请作者喝一杯咖啡 ☕</div>
            </div>
            <div style={{display:'flex',justifyContent:'center',gap:'32px',margin:'20px 0'}}>
              <div style={{textAlign:'center',width:200,height:200,background:'#fff',borderRadius:'8px',padding:12,display:'flex',alignItems:'center',justifyContent:'center'}}>
                <img src={donateWechatImg} alt="微信支付" style={{maxWidth:'100%',maxHeight:'100%',width:'auto',height:'auto',objectFit:'contain'}} />
              </div>
              <div style={{textAlign:'center',width:200,height:200,background:'#fff',borderRadius:'8px',padding:12,display:'flex',alignItems:'center',justifyContent:'center'}}>
                <img src={donateAlipayImg} alt="支付宝" style={{maxWidth:'100%',maxHeight:'100%',width:'auto',height:'auto',objectFit:'contain'}} />
              </div>
            </div>
            <div style={{display:'flex',justifyContent:'center',gap:'48px',marginBottom:16}}>
              <span style={{fontSize:'12px',color:'var(--text-dim)'}}>微信支付</span>
              <span style={{fontSize:'12px',color:'var(--text-dim)'}}>支付宝</span>
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => setDonateOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 🎨 外观切换弹窗 */}
      {themeOpen && (
        <div className="overlay" onClick={() => setThemeOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>🎨 外观设置</h3>
            <div style={{margin:'16px 0'}}>
              {[
                { key:'system', label:'跟随系统', desc:'自动匹配 Windows 深色/浅色模式' },
                { key:'dark', label:'深色模式', desc:'暗色赛博朋克风格' },
                { key:'light', label:'浅色模式', desc:'明亮清新界面' },
              ].map(opt => (
                <div key={opt.key}
                  className={`dropdown-item ${themeMode===opt.key ? 'active' : ''}`}
                  onClick={() => {
                    setThemeMode(opt.key as any);
                    applyTheme(opt.key);
                    localStorage.setItem('codexhub-theme', opt.key);
                  }}
                  style={{display:'flex',flexDirection:'column',alignItems:'flex-start',padding:'12px 16px',gap:4,cursor:'pointer',borderRadius:8,marginBottom:6,background:themeMode===opt.key?'rgba(0,240,255,0.08)':'transparent',border:themeMode===opt.key?'1px solid rgba(0,240,255,0.3)':'1px solid transparent'}}>
                  <div style={{fontWeight:600}}>{opt.label}</div>
                  <div style={{fontSize:11,color:'var(--text2)'}}>{opt.desc}</div>
                </div>
              ))}
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => setThemeOpen(false)}>确定</button>
            </div>
          </div>
        </div>
      )}

      {/* 🔄 版本更新弹窗 */}
      {updateOpen && (
        <div className="overlay" onClick={() => setUpdateOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:520,maxHeight:'80vh',overflowY:'auto'}}>
            <h3>🔄 版本更新</h3>

            {/* 版本检测状态 */}
            <div style={{display:'flex',flexDirection:'column',alignItems:'center',gap:10,margin:'16px 0',padding:'16px 0',borderBottom:'1px solid var(--border)'}}>
              {updateChecking ? (
                <>
                  <div style={{fontSize:32}}>⏳</div>
                  <div style={{color:'var(--text)',fontSize:14}}>正在检测版本...</div>
                </>
              ) : (
                <>
                  <div style={{fontSize:28}}>{isUpdateAvailable ? '🆕' : '✅'}</div>
                  <div style={{fontSize:14,color:'var(--text)'}}>当前版本: {currentVersion}</div>
                  {latestVersion && (
                    <div style={{fontSize:13,color:isUpdateAvailable ? 'var(--accent)' : 'var(--text-dim)',marginTop:2}}>
                      最新版本: {latestVersion}
                    </div>
                  )}
                  {!latestVersion && !updateChecking && (
                    <div style={{fontSize:13,color:'var(--text-dim)',marginTop:2}}>检测失败</div>
                  )}
                </>
              )}
              {/* 下载进度条 */}
              {downloadProgress && (
                <div style={{margin:'8px 0',width:'100%'}}>
                  <div style={{display:'flex',justifyContent:'space-between',fontSize:12,color:'var(--text-dim)',marginBottom:4}}>
                    <span>{downloadProgress.status === 'installing' ? '正在安装...' : downloadProgress.status === 'restarting' ? '即将重启...' : '正在下载...'}</span>
                    <span>{downloadProgress.progress}%</span>
                  </div>
                  <div style={{width:'100%',height:8,background:'var(--border)',borderRadius:4,overflow:'hidden'}}>
                    <div style={{width: `${downloadProgress.progress}%`, height:'100%', background: downloadProgress.error ? '#f87171' : 'linear-gradient(90deg, #00f0ff, #a855f7)', transition:'width 0.3s'}} />
                  </div>
                  {downloadProgress.error && (
                    <div style={{fontSize:11,color:'#f87171',marginTop:4}}>{downloadProgress.error}</div>
                  )}
                  {downloadProgress.total > 0 && !downloadProgress.error && (
                    <div style={{fontSize:10,color:'var(--text-dim)',marginTop:4}}>
                      {Math.round(downloadProgress.downloaded/1024/1024*10)/10} MB / {Math.round(downloadProgress.total/1024/1024*10)/10} MB
                    </div>
                  )}
                </div>
              )}
              
              {/* 按钮区 */}
              <div style={{display:'flex',gap:8,marginTop:12}}>
                {!updateChecking && isUpdateAvailable && !downloadProgress && (
                  <button className="btn-accent" onClick={handleDownloadUpdate}>下载更新</button>
                )}
                {!updateChecking && !isUpdateAvailable && !downloadProgress && (
                  <span style={{fontSize:13,color:'var(--text-dim)',padding:'8px 0'}}>✅ 已是最新版本</span>
                )}
                <button className="btn-sm" onClick={() => checkVersion()} disabled={updateChecking}>检测更新</button>
                <button className="btn-sm" onClick={() => { setUpdateOpen(false); setDownloadProgress(null); }}>{t('common.close')}</button>
              </div>
            </div>

            {/* 更新日志 */}
            <div style={{margin:'8px 0'}}>
              <h4 style={{fontSize:13,color:'var(--accent)',marginBottom:8,fontWeight:600}}>{t('changelog.title')}</h4>
              <div style={{fontSize:12,color:'var(--text2)',lineHeight:1.8}}>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.2.6</div>
                  <div>• 新增「模型 → 免费额度」面板：内置 CC0-1.0 官方免费 LLM API 目录（23 厂商 / 96 模型）、需求预设与一键导入 Provider</div>
                  <div>• 内置 CC0 智能体技能 skills/free-llm-apis，提供免费额度推荐与官方领取入口</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.2.3</div>
                  <div>• 修复「检测更新→下载更新」报 builder error：下载地址不再被整串错误 URL 编码</div>
                  <div>• 未登录不展示历史对话，登出立即清空会话；登录后只加载当前账号的对话</div>
                </div>
                                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.2.2</div>
                  <div>• 浏览器式多标签页：每个标签独立会话，Ctrl+T 新建 / Ctrl+W 关闭、双击重命名、中键关闭、滚轮横滑</div>
                  <div>• 内置预览标签：🌐 按钮或 Ctrl+Alt+B 开预览标签，内嵌渲染本地服务 / 生成的网页（地址栏 + 刷新，默认 http://localhost:5173）</div>
                  <div>• 右侧栏新增「概览」：会话轮次 / 提问与回复数 / 代码块 / 附件统计，最近诉求与最新进展一目了然</div>
                  <div>• 右侧栏默认收起，仅在回复含代码块 / 总结类关键词 / 长文本时自动展开，不再常驻占屏</div>
                  <div>• bundle 离线安装链路 hotfix：Windows 文件占用场景下跨盘改名改为逐文件复制，安装不再中途失败</div>
                  <div>• 补齐 v0.1.10 ~ v0.2.2 更新日志；修正关于页与标题栏版本号显示</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.2.2</div>
                  <div>• 工具离线安装三个真根因修复：安装/升级后等待文件句柄释放、清理 .old-* 目录下残留的 node/npm 孤儿进程、版本号优先读取 manifest.json</div>
                  <div>• 升级与安装两条链路均已修复，失败原因直接显示在弹窗内</div>
                  <div>• 新增右侧栏「概述 / 预览」面板（Markdown 渲染与会话概览）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.2.0</div>
                  <div>• 工具安装/升级失败时，在弹窗内直接显示失败原因（预构建包缺失 / 清单读取失败 / bundle 文件未上传等），不再只转圈</div>
                  <div>• 失败自动回退到 npm 安装时给出明确提示与进度，升级链路可观测</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.12</div>
                  <div>• 工程化加固与构建链路修复；外部插件 ext__ 工具路由与权限链路完善</div>
                  <div>• 多次同版本覆盖部署，持续完善工具安装链路</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.11</div>
                  <div>• 子 Agent 委派（delegate_agent）</div>
                  <div>• 三档权限模式 + 状态条 + 完全访问按钮</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.10</div>
                  <div>• Phase 3 Plugin 化内核 v1：Plugin trait + ToolRegistry + 内置插件分组，零行为变更</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.9</div>
                  <div>• 修复 MCP / 外部插件启动子进程弹出命令符黑窗口（Windows 隐藏控制台窗口）</div>
                  <div>• 修复「刷新 MCP 工具」卡死（并发连接 + 单服务器超时，实测 120s→32s）</div>
                  <div>• 修正 filesystem 预设的 %USERPROFILE% 未展开，默认禁用已下线的 MCP 模板</div>
                  <div>• MCP 工具可视化改为读运行时注册表，规避外键冲突导致工具列表不显示</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.8</div>
                  <div>• 新增 Phase 4 外部插件注册表链路真实子进程端到端验证</div>
                  <div>• 修复外部插件工具绕过权限检查、硬拒绝在自动模式下失效的问题</div>
                  <div>• 修复主链路 ext__ 工具误判为技能调用（外部插件无法执行的路由缺陷）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.7</div>
                  <div>• Phase 1 事件溯源会话回放面板（完整事件流可视化）</div>
                  <div>• Phase 2 capability seam 能力权限面板（7 项能力 + 硬拒绝开关）</div>
                  <div>• Phase 3 Plugin 化内核 v1.2（内置工具迁入 plugins/ 模块，零行为变更）</div>
                  <div>• 技能市场面板改为顶部标签页（技能库 / 外部插件）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.6</div>
                  <div>• 品牌升级为 GenHub（原 CodexHub CN）</div>
                  <div>• 平台账号登录 / 注册（聊天记录本地持久化）</div>
                  <div>• 多 Agent 协作（主 Agent 派发子任务 + 汇总）</div>
                  <div>• 自然语言定时任务（对话建任务自动执行）</div>
                  <div>• 沙箱代码运行（Python / JS / Shell）</div>
                  <div>• 所有弹窗支持拖动</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.5</div>
                  <div>• 品牌更名 GenHub，统一图标与配色</div>
                  <div>• 登录认证与用户体系</div>
                  <div>• 截图增强（自由选区 / 窗口识别 / 工具栏跟随）</div>
                  <div>• 模型库详情页更新</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.4</div>
                  <div>• 三屏布局与文件树</div>
                  <div>• Git 操作面板</div>
                  <div>• 全屏模式</div>
                  <div>• 全面中文化</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.3</div>
                  <div>• Code Runner 多语言执行 + stdin</div>
                  <div>• 模型 combobox 与版本动态获取</div>
                  <div>• Grok Build 集成</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.2</div>
                  <div>• 本地反向代理网关（API Key 注入）</div>
                  <div>• 公告系统</div>
                  <div>• 使用手册清理</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.1</div>
                  <div>• 截图功能（自由选区 + canvas 裁剪 + 工具栏）</div>
                  <div>• 文件附件（图片 / 文本上传 + 缩略图）</div>
                  <div>• 技能市场重构（用户上传 / 出厂内置）</div>
                  <div>• 技能调用：5秒去重 + tools 字段流式解析 + 对话框高亮</div>
                  <div>• Token 账本（费用 / 余额 / 趋势）</div>
                  <div>• 清理存储空间</div>
                  <div>• 修复 dist 目录同步（vite 与 Tauri 读取路径不一致）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.1.0</div>
                  <div>• 新增 eaKe API 统一中转（推荐）</div>
                  <div>• 技能市场（313 个技能，WordPress API）</div>
                  <div>• Agent 管理（版本检测/一键升级/诊断冲突）</div>
                  <div>• MCP 管理（21 个预设服务）</div>
                  <div>• NSIS 中文卸载界面</div>
                  <div>• 一键安装弹窗 + 已安装工具卸载</div>
                  <div>• Provider 申请 API Key 链接全覆盖</div>
                  <div>• 6 个工具专属彩色 SVG 图标</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.9</div>
                  <div>• 修复了已知 BUG，增强可用性（过渡版本）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.8</div>
                  <div>• 修复了已知 BUG，增强可用性（过渡版本）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.7</div>
                  <div>• 修复了已知 BUG，增强可用性（过渡版本）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.6</div>
                  <div>• 修复了已知 BUG，增强可用性（过渡版本）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.5</div>
                  <div>• 修复了已知 BUG，增强可用性（过渡版本）</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.4</div>
                  <div>• 内嵌终端管理（6 个 AI CLI 工具）</div>
                  <div>• 终端切换视图自动重连</div>
                  <div>• 浅色/深色主题切换优化</div>
                  <div>• 数据导入/导出功能</div>
                  <div>• 启动 Splash 屏幕优化</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.3</div>
                  <div>• 流式聊天界面（SSE）</div>
                  <div>• 52px 图标轨道 UI 布局</div>
                  <div>• 会话管理 & 历史记录</div>
                  <div>• 自动版本检测 & 更新</div>
                  <div>• 系统托盘 + 单例运行</div>
                </div>
                <div style={{marginBottom:12}}>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.2</div>
                  <div>• 18 个 Provider 一键切换</div>
                  <div>• 6 个 CLI 工具检测与安装</div>
                  <div>• MCP 服务管理</div>
                  <div>• 用量统计与告警</div>
                  <div>• 配置模板系统</div>
                </div>
                <div>
                  <div style={{color:'var(--text)',fontWeight:500}}>v0.0.1</div>
                  <div>• 项目初始化与基础架构</div>
                  <div>• 单工具聊天框架搭建</div>
                </div>
              </div>
            </div>

            {/* 更新日志标题 */}
            <div style={{margin:'12px 0 8px 0',paddingTop:12,borderTop:'1px solid var(--border)'}}>
              <h4 style={{fontSize:13,color:'var(--accent)',fontWeight:600}}>{t('changelog.title')}</h4>
            </div>
          </div>
        </div>
      )}

      {/* 💬 意见反馈弹窗 */}
      {feedbackOpen && <FeedbackModal onClose={() => setFeedbackOpen(false)} />}

      {/* 🧩 技能市场弹窗 */}
      {skillsModalOpen && (
        <div className="overlay" onClick={() => setSkillsModalOpen(false)}>
          <div className="modal-box modal-lg" onClick={e => e.stopPropagation()} style={{maxWidth:1000,maxHeight:'85vh',overflow:'auto'}}>
            <Suspense fallback={<div style={{padding:40,color:'var(--text3)',textAlign:'center'}}>加载中...</div>}><SkillsPanel toolId={activeTool} onClose={() => { setSkillsModalOpen(false); setActiveView('chat'); }} onToast={showToast} /></Suspense>
          </div>
        </div>
      )}

      {/* 📦 内置技能弹窗 */}
      {bundledSkillsOpen && (
        <div style={{
          position:'fixed',left:0,top:0,width:'100vw',height:'100vh',
          background:'rgba(0,0,0,0.8)',
          zIndex:9990,
          overflow:'auto'
        }} onClick={() => setBundledSkillsOpen(false)}>
          <div onClick={e => e.stopPropagation()} style={{
            position:'relative',top:'50%',transform:'translateY(-50%)',
            margin:'0 auto',
            background:'#111119',
            border:'1px solid #333',
            borderRadius:14,
            padding:24,
            maxWidth:800,
            boxShadow:'0 16px 48px rgba(0,0,0,0.6)',
            color:'#e0e0e0'
          }}>
            <div style={{display:'flex',alignItems:'center',justifyContent:'space-between',marginBottom:16,padding:'0 2px',borderBottom:'1px solid #333'}}>
              <h3 style={{margin:0,color:'#e0e0e0',fontSize:16,fontWeight:700}}>{t('modal.bundledSkills')} (11)</h3>
              <button onClick={() => setBundledSkillsOpen(false)} style={{background:'transparent',border:'none',color:'#888',fontSize:18,cursor:'pointer',padding:'2px 8px',lineHeight:1}}>✕</button>
            </div>
            <BundledSkillsPanel toolId={activeTool} onClose={() => setBundledSkillsOpen(false)} onToast={showToast} onSkillInvoked={() => setBundledSkillsOpen(false)} />
          </div>
        </div>
      )}

      {/* 🔌 MCP 配置弹窗 */}
      {mcpModalOpen && (
        <div className="overlay" onClick={() => setMcpModalOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:680,maxHeight:'80vh',overflow:'auto'}}>
            <h3>{t('modal.mcpConfig')}</h3>
            <p style={{fontSize:13,color:'var(--text2)',marginBottom:16}}>{t('modal.mcpConfigDesc')}</p>
            <div style={{display:'flex',flexDirection:'column',gap:8}}>
              {[
                {name:'filesystem',desc:'本地文件系统读写',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-filesystem C:/Users',icon:'📁'},
                {name:'fetch',desc:'网页抓取与内容提取',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-fetch',icon:'🌐'},
                {name:'github',desc:'GitHub 仓库操作(Issue/PR/Code)',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-github',icon:'🐙'},
                {name:'brave-search',desc:'Brave 网页搜索 API',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-brave-search',icon:'🔍'},
                {name:'memory',desc:'知识图谱记忆服务',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-memory',icon:'🧠'},
                {name:'slack',desc:'Slack 消息集成',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-slack',icon:'💬'},
                {name:'postgres',desc:'PostgreSQL 数据库查询',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-postgres',icon:'🐘'},
                {name:'puppeteer',desc:'浏览器自动化(截图/交互)',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-puppeteer',icon:'🎭'},
                {name:'sequential-thinking',desc:'链式推理思考增强',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-sequential-thinking',icon:'🧮'},
                {name:'everything',desc:'Windows 本地文件极速搜索',transport:'stdio',cmd:'npx',args:'-y @modelcontextprotocol/server-everything',icon:'⚡'},
              ].map(s => (
                <div key={s.name} style={{display:'flex',alignItems:'center',gap:12,padding:'10px 12px',borderRadius:8,border:'1px solid var(--border)',background:'var(--bg3)'}}>
                  <span style={{fontSize:22}}>{s.icon}</span>
                  <div style={{flex:1,minWidth:0}}>
                    <div style={{fontWeight:600,fontSize:13}}>{s.name}</div>
                    <div style={{fontSize:11,color:'var(--text2)'}}>{s.desc}</div>
                    <div style={{fontSize:10,color:'var(--text3)',marginTop:2,fontFamily:'monospace'}}>{s.cmd} {s.args}</div>
                  </div>
                  <span style={{fontSize:11,padding:'3px 8px',borderRadius:4,background:'rgba(0,240,255,0.1)',color:'var(--accent)'}}>{s.transport}</span>
                </div>
              ))}
            </div>
            <div style={{textAlign:'right',marginTop:16}}>
              <button className="btn" onClick={() => setMcpModalOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 🛡️ 审计日志 & 权限策略弹窗 */}
      {auditOpen && (
        <HarnessAuditModal onClose={() => setAuditOpen(false)} />
      )}

      {/* 🏪 供应商管理弹窗(合并:列表+添加) */}
      {providerModalOpen && (
        <div className="overlay" onClick={() => setProviderModalOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:720,maxHeight:'85vh',overflow:'auto'}}>
            <h3>{t('modal.provider')}</h3>
            <p style={{fontSize:13,color:'var(--text2)',marginBottom:16}}>{t('modal.providerDesc')}</p>

            {/* 已配置供应商列表 */}
            <div style={{marginBottom:20}}>
              <div style={{fontWeight:600,fontSize:13,marginBottom:10,color:'var(--cyan)'}}>📋 已配置供应商 ({providers.length})</div>
              {providers.length === 0 ? (
                <div style={{padding:20,textAlign:'center',color:'var(--text2)',background:'var(--bg2)',borderRadius:8}}>
                  t('modal.providerEmpty')
                </div>
              ) : (
                <div style={{maxHeight:280,overflowY:'auto',display:'grid',gridTemplateColumns:'1fr 1fr',gap:8}}>
                  {providers.map(p => {
                    const hasKey = !!p.api_key;
                    const isActive = tools.some(t => t.active_provider_id === p.id);
                    return (
                      <div key={p.id} style={{
                        padding:'10px 12px',
                        borderRadius:8,
                        border:`1px solid ${isActive ? 'var(--accent)' : 'var(--border)'}`,
                        background:isActive ? 'rgba(0,240,255,0.05)' : 'var(--card)',
                        display:'flex',
                        alignItems:'center',
                        gap:10
                      }}>
                        <span style={{fontSize:20}}>{PROVIDER_LOGOS[p.id] || p.icon}</span>
                        <div style={{flex:1,minWidth:0}}>
                          <div style={{fontWeight:600,fontSize:13}}>{p.name}</div>
                          <div style={{fontSize:10,color:'var(--text2)',marginTop:2,overflow:'hidden',textOverflow:'ellipsis',whiteSpace:'nowrap'}}>
                            {p.base_url}
                          </div>
                          <div style={{fontSize:11,marginTop:4}}>
                            {hasKey ? <span style={{color:'#4ade80'}}>{t('modal.providerKeyOk')}</span> : <span style={{color:'#f87171'}}>{t('modal.providerKeyNo')}</span>}
                            {isActive && <span style={{marginLeft:8,color:'var(--accent)'}}>{t('modal.providerActive')}</span>}
                          </div>
                        </div>
                        <div style={{display:'flex',flexDirection:'column',gap:4}}>
                          <button className="btn-sm" style={{fontSize:10,padding:'3px 8px'}} onClick={() => { setKeyFor(p.id); setKeyVal(p.api_key || ''); setProviderModalOpen(false); }}>🔑</button>
                          {p.category !== 'domestic' && (
                            <button className="btn-sm" style={{fontSize:10,padding:'3px 8px',color:'#f87171'}} onClick={async () => { await delProv(p.id); setToast(t('toast.deleted') + p.name); }}>🗑</button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {/* 添加新供应商 */}
            <div style={{borderTop:'1px solid var(--border)',paddingTop:16}}>
              <div style={{fontWeight:600,fontSize:13,marginBottom:10}}>{t('modal.providerAdd')}</div>
              <div style={{display:'grid',gridTemplateColumns:'1fr 1fr',gap:8}}>
                <div className="field"><label>ID</label><input placeholder="my-provider" value={newP.id} onChange={e => setNewP({...newP,id:e.target.value})} style={inp} /></div>
                <div className="field"><label>{t('modal.providerName')}</label><input placeholder={t('modal.providerNamePlaceholder')} value={newP.name} onChange={e => setNewP({...newP,name:e.target.value})} style={inp} /></div>
                <div className="field" style={{gridColumn:'1/-1'}}><label>Base URL</label><input placeholder="https://api.example.com/v1" value={newP.base_url} onChange={e => setNewP({...newP,base_url:e.target.value})} style={inp} /></div>
                <div className="field"><label>{t('modal.providerIcon')}</label><input placeholder="🟢" value={newP.icon} onChange={e => setNewP({...newP,icon:e.target.value})} style={inp} /></div>
                <div className="field">
                  <label>{t('modal.providerCategory')}</label>
                  <select value={newP.category} onChange={e => setNewP({...newP,category:e.target.value})} style={inp}>
                    <option value="domestic">{t('modal.providerCatDomestic')}</option>
                    <option value="overseas">{t('modal.providerCatOverseas')}</option>
                    <option value="relay">{t('modal.providerCatRelay')}</option>
                    <option value="official">{t('modal.providerCatOfficial')}</option>
                  </select>
                </div>
              </div>
              <div style={{marginTop:12,textAlign:'right'}}>
                <button className="btn-accent" onClick={async () => {
                  if (!newP.id.trim() || !newP.name.trim() || !newP.base_url.trim()) {
                    setToast(t('toast.fillComplete'));
                    return;
                  }
                  await addProv();
                  setToast(t('toast.providerAdded') + newP.name);
                }}>{t('btn.addProvider')}</button>
              </div>
            </div>

            <div style={{textAlign:'right',marginTop:16,borderTop:'1px solid var(--border)',paddingTop:12}}>
              <button className="btn" onClick={() => setProviderModalOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 📥 缓存清理弹窗 */}
      {cacheCleanOpen && (
        <div className="overlay" onClick={() => setCacheCleanOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>{t('modal.cacheClean')}</h3>
            <div style={{display:'flex',flexDirection:'row',gap:10,margin:'16px 0'}}>
              <button
                className="btn-sm"
                style={{borderColor:'#ff6b6b',color:'#ff6b6b',flex:1,padding:'10px 0'}}
                onClick={async () => {
                  if (!confirm(t('confirm.clearCache'))) return;
                  try {
                    await invoke('clear_all_cache');
                    showToast('✅ 缓存已清除');
                    await loadData();
                  } catch (e: any) {
                    showToast('❌ 清除失败: ' + (e?.message || e));
                  }
                }}
              >
                🗑️ 清除缓存
              </button>
              <button
                className="btn-sm"
                style={{borderColor:'#e67e22',color:'#e67e22',flex:1,padding:'10px 0'}}
                onClick={async () => {
                  if (!confirm(t('confirm.cleanSession'))) return;
                  try {
                    const result = await invoke('cleanup_sessions_cache', { keepCheckpoints: 1 }) as any;
                    const fmtBytes = (bytes: number) => {
                      if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(1) + ' GB';
                      if (bytes >= 1048576) return (bytes / 1048576).toFixed(1) + ' MB';
                      if (bytes >= 1024) return (bytes / 1024).toFixed(1) + ' KB';
                      return bytes + ' B';
                    };
                    showToast(`✅ 清理完成：删了 ${result.deleted_files} 个文件，释放 ${fmtBytes(result.freed_bytes)}`);
                  } catch (e: any) {
                    showToast('❌ 清理失败: ' + (e?.message || e));
                  }
                }}
              >
                🧹 清理存储空间
              </button>
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => setCacheCleanOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 📥 数据管理弹窗 */}
      {dataOpen && (
        <div className="overlay" onClick={() => setDataOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>{t('modal.data')}</h3>
            <div style={{display:'flex',flexDirection:'column',gap:10,margin:'16px 0'}}>
              <div className="dropdown-item" onClick={() => { exportCfg(); setDataOpen(false); }}>
                {t('modal.dataExport')}
              </div>
              <div className="dropdown-item" onClick={() => (document.getElementById('import-file-input') as HTMLInputElement)?.click()}>
                {t('modal.dataImport')}
              </div>
              <input
                id="import-file-input"
                type="file"
                accept=".json"
                style={{display:'none'}}
                onChange={async (e: React.ChangeEvent<HTMLInputElement>) => {
                  const file = e.target.files?.[0];
                  if (!file) return;
                  showToast('调试: 开始导入 ' + file.name);
                  const text = await file.text();
                  try {
                    const data = JSON.parse(text);
                    showToast('调试: JSON 解析成功, 开始调用后端...');
                    const result = await invoke('import_all_configs', { data, merge: true }) as any;
                    showToast(result.message || t('toast.importSuccess'));
                    await loadData();
                    if (dataOpen) loadMcp();
                  } catch (err: any) {
                    showToast(t('toast.importFail') + (err?.message || err));
                  }
                  setDataOpen(false);
                }}
              />
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => setDataOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 🔌 MCP 管理弹窗 */}
      {mcpOpen && (
        <div className="overlay" onClick={() => setMcpOpen(false)}>
          <div className="modal-box modal-lg" onClick={e => e.stopPropagation()}>
            <div className="modal-header">
              <h3>{t('modal.mcpManage')}</h3>
            </div>
            <div className="modal-body">
              {/* 📋 我的服务器 */}
              <div style={{fontWeight:600,fontSize:13,marginBottom:8,color:'var(--cyan)'}}>📋 我的服务器 <span style={{fontSize:10,color:'var(--text2)'}}>({mcpServers.length})</span> · 已接入 Agent 工具 <span style={{fontSize:10,color:'var(--cyan)'}}>{mcpToolCount}</span></div>
              <div style={{display:'flex',gap:10,marginBottom:8,flexWrap:'wrap'}}>
                <button className="btn-sm btn-accent" disabled={mcpBusy} onClick={async () => { setMcpBusy(true); setMcpFeedback({msg:'⏳ 正在启动 MCP 服务器…', ok:true}); try { const r = await invoke('start_all_mcp') as string; setMcpFeedback({msg:r, ok:true}); } catch(e:any){ setMcpFeedback({msg:e.toString(), ok:false}); } finally { setMcpBusy(false); } loadMcp(); }}>{mcpBusy ? '⏳ 启动中…' : t('modal.mcpStartAll')}</button>
                <button className="btn-sm" style={{color:'#f87171'}} disabled={mcpBusy} onClick={async () => { setMcpBusy(true); setMcpFeedback({msg:'⏳ 正在停止 MCP 服务器…', ok:true}); try { const r = await invoke('stop_all_mcp') as string; setMcpFeedback({msg:r, ok:true}); } catch(e:any){ setMcpFeedback({msg:e.toString(), ok:false}); } finally { setMcpBusy(false); } loadMcp(); }}>{mcpBusy ? '⏹ 停止中…' : t('modal.mcpStopAll')}</button>
                <button className="btn-sm" style={{borderColor:'var(--cyan)',color:'var(--cyan)'}} disabled={mcpBusy} onClick={async () => {
                  try {
                    const r = await invoke('refresh_mcp_tools') as any;
                    const cnt = r?.total ?? 0;
                    setMcpFeedback({msg:`✅ 已发现 ${cnt} 个 MCP 工具`, ok:true});
                  } catch(e:any){ setMcpFeedback({msg:'刷新失败: '+e.toString(), ok:false}); }
                  loadMcp();
                }}>🔄 刷新工具</button>
              </div>
              {mcpServers.length === 0 ? (
                <div style={{color:'var(--text2)',fontSize:13,padding:12,marginBottom:8,background:'var(--bg2)',borderRadius:8}}>{t('modal.mcpEmpty')}</div>
              ) : (
                <div style={{maxHeight:160,overflowY:'auto',marginBottom:16}}>
                  {mcpServers.map(s => (
                    <div key={s.id} style={{background:'var(--card)',borderRadius:8,padding:'8px 12px',marginBottom:6,display:'flex',alignItems:'center',justifyContent:'space-between'}}>
                      <div>
                        <div style={{fontWeight:600,fontSize:12}}>
                          {s.name} 
                          <span style={{fontSize:10,color:'var(--cyan)'}}>{s.transport}</span>
                          {s.running && <span style={{fontSize:10,color:'#10b981',marginLeft:4}}>{t('modal.mcpRunning')}</span>}
                        </div>
                        <div style={{fontSize:10,color:'var(--text2)',marginTop:1}}>{s.command || s.url || ''}</div>
                      </div>
                      <div style={{display:'flex',gap:4}}>
                        {s.transport === 'stdio' && (
                          s.running ? (
                            <button className="btn-sm" style={{fontSize:11,padding:'2px 8px',color:'#f87171'}} onClick={async () => { 
                              try { const r = await invoke('stop_mcp_server', { id: s.id }) as string; setMcpFeedback({msg:r, ok:true}); } catch(e:any){ setMcpFeedback({msg:e.toString(), ok:false}); }
                              loadMcp();
                            }}>{t('modal.mcpStop')}</button>
                          ) : (
                            <button className="btn-sm btn-accent" style={{fontSize:11,padding:'2px 8px'}} onClick={async () => { 
                              try { const r = await invoke('start_mcp_server', { id: s.id }) as string; setMcpFeedback({msg:r, ok:true}); } catch(e:any){ setMcpFeedback({msg:e.toString(), ok:false}); }
                              loadMcp();
                            }}>{t('modal.mcpStart')}</button>
                          )
                        )}
                        <button className="btn-sm" style={{fontSize:11,padding:'2px 8px'}} onClick={() => { setMcpEditing(s); }}>编辑</button>
                        <button className="btn-sm" style={{color:'#f87171',fontSize:11,padding:'2px 8px'}} onClick={async () => { await invoke('delete_mcp_server', { id: s.id }); setMcpFeedback({msg:t('toast.deleted') + s.name, ok:true}); loadMcp(); }}>删除</button>
                      </div>
                      {(mcpServerTools[s.id] && mcpServerTools[s.id].length > 0) && (
                        <div style={{display:'flex',flexWrap:'wrap',gap:4,marginTop:6}}>
                          {mcpServerTools[s.id].map((tn: string, i: number) => (
                            <span key={i} style={{fontSize:10,padding:'2px 7px',borderRadius:6,background:'rgba(0,240,255,0.10)',color:'var(--cyan)',border:'1px solid rgba(0,240,255,0.25)'}}>{tn}</span>
                          ))}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              )}
              {/* 反馈 Banner */}
              {mcpFeedback && (
                <div style={{marginBottom:12,padding:'8px 12px',background:mcpFeedback.ok ? 'rgba(0,240,255,0.08)' : 'rgba(248,113,113,0.08)',border:'1px solid '+mcpFeedback.ok ? 'rgba(0,240,255,0.3)' : 'rgba(248,113,113,0.3)',borderRadius:8,fontSize:12,color:mcpFeedback.ok ? 'var(--cyan)' : '#f87171'}}>
                  {mcpFeedback.msg}
                </div>
              )}
              {/* 编辑/添加表单（独立于 tab，随时可见） */}
              {mcpEditing && (
                <div style={{marginBottom:12,paddingTop:12,borderTop:'1px solid var(--border)'}}>
                  <div style={{fontWeight:600,fontSize:13,marginBottom:8}}>{mcpEditing.id ? t('modal.mcpEditTitle') : t('modal.mcpAddTitle')}</div>
                  <div style={{display:'grid',gridTemplateColumns:'1fr 1fr',gap:8}}>
                    <input placeholder={t('modal.mcpNamePlaceholder')} value={mcpEditing.name} onChange={e => setMcpEditing({...mcpEditing, name: e.target.value})} style={inp} />
                    <select value={mcpEditing.transport} onChange={e => setMcpEditing({...mcpEditing, transport: e.target.value})} style={inp}>
                      <option value="stdio">stdio</option>
                      <option value="sse">sse</option>
                      <option value="http">http</option>
                    </select>
                    {mcpEditing.transport === 'stdio' ? (
                      <><input placeholder={t('modal.mcpCmdPlaceholder')} value={mcpEditing.command||''} onChange={e => setMcpEditing({...mcpEditing, command: e.target.value})} style={inp} />
                      <input placeholder={t('modal.mcpArgsPlaceholder')} value={mcpEditing.args||''} onChange={e => setMcpEditing({...mcpEditing, args: e.target.value})} style={inp} /></>
                    ) : (
                      <input placeholder="URL" value={mcpEditing.url||''} onChange={e => setMcpEditing({...mcpEditing, url: e.target.value})} style={{...inp,gridColumn:'1/-1'}} />
                    )}
                    <input placeholder={t('modal.mcpEnvPlaceholder')} value={mcpEditing.env||''} onChange={e => setMcpEditing({...mcpEditing, env: e.target.value})} style={{...inp,gridColumn:'1/-1'}} />
                  </div>
                  <div style={{marginTop:8,display:'flex',gap:8}}>
                    <button className="btn-accent" onClick={async () => {
                      try {
                        if (mcpEditing.id) {
                          await invoke('update_mcp_server', {
                            id: mcpEditing.id,
                            name: mcpEditing.name,
                            transport: mcpEditing.transport,
                            command: mcpEditing.command || null,
                            args: mcpEditing.args || null,
                            url: mcpEditing.url || null,
                            env: mcpEditing.env || null,
                            headers: mcpEditing.headers || null,
                            enabled: mcpEditing.enabled !== false,
                          });
                        } else {
                          await invoke('add_mcp_server', {
                            id: mcpEditing.name.toLowerCase().replace(/\s+/g,''),
                            name: mcpEditing.name,
                            transport: mcpEditing.transport,
                            command: mcpEditing.command || null,
                            args: mcpEditing.args || null,
                            url: mcpEditing.url || null,
                            env: mcpEditing.env || null,
                            headers: mcpEditing.headers || null,
                          });
                        }
                        setMcpEditing(null); loadMcp();
                        showToast('✅ 已保存');
                      } catch (e: any) {
                        showToast('❌ 保存失败: ' + (e?.message || e));
                      }
                    }}>{t('modal.mcpSave')}</button>
                    <button className="btn-sm" onClick={() => setMcpEditing(null)}>{t('common.cancel')}</button>
                  </div>
                </div>
              )}
              {/* 📦 预设模板 / 🔍 在线发现 */}
              <div style={{borderTop:'1px solid var(--border)',paddingTop:12}}>
                {/* Tab 切换 */}
                <div style={{display:'flex',gap:0,marginBottom:12,borderBottom:'1px solid var(--border)'}}>
                  <button className={`btn-sm ${mcpTab==='presets' ? 'btn-accent' : ''}`} style={{borderBottomLeftRadius:0,borderBottomRightRadius:0,borderBottom:'none'}} onClick={() => setMcpTab('presets')}>📦 预设模板</button>
                  <button className={`btn-sm ${mcpTab==='discover' ? 'btn-accent' : ''}`} style={{borderBottomLeftRadius:0,borderBottomRightRadius:0,borderBottom:'none'}} onClick={() => setMcpTab('discover')}>🔍 在线发现</button>
                </div>
                {/* 预设模板 Tab */}
                {mcpTab === 'presets' && (
                  <>
                    <div style={{fontWeight:600,fontSize:13,marginBottom:8,color:'var(--cyan)'}}>📦 预设模板 <span style={{fontSize:10,color:'var(--text2)'}}>({MCP_PRESETS.length} 个)</span></div>
                    <div className="skill-grid">
                      {MCP_PRESETS.map(p => (
                        <div key={p.id} className="skill-card" style={{position:'relative'}}>
                          <div className="skill-card-name">{p.name}</div>
                          <div className="skill-card-desc">{p.category} · {p.command}</div>
                          {p.desc && <div style={{fontSize:10,color:'var(--text2)',marginTop:2}}>{p.desc}</div>}
                          <button className="btn-sm btn-accent" style={{marginTop:6,width:'100%',fontSize:11}} onClick={async (e) => {
                            e.stopPropagation();
                            try {
                              await invoke('add_mcp_server', {
                                id: p.id,
                                name: p.name,
                                transport: p.transport || 'stdio',
                                command: p.command || null,
                                args: p.args || null,
                                url: (p as any).url || null,
                                env: p.env || null,
                                headers: (p as any).headers || null,
                              });
                              loadMcp();
                              setMcpFeedback({msg:'✅ 已添加 '+p.name, ok:true});
                            } catch (e: any) {
                              setMcpFeedback({msg:'❌ 添加失败: ' + (e?.message || e), ok:false});
                            }
                          }}>+ 添加到服务器列表</button>
                        </div>
                      ))}
                    </div>
                  </>
                )}
                {/* 在线发现 Tab */}
                {mcpTab === 'discover' && (
                  <>
                    <div style={{fontWeight:600,fontSize:13,marginBottom:8,color:'var(--cyan)'}}>🔍 在线发现 <span style={{fontSize:10,color:'var(--text2)'}}>(GitHub API)</span></div>
                    {/* 搜索栏 */}
                    <div style={{display:'flex',gap:6,marginBottom:12}}>
                      <input placeholder="搜索 MCP server（如：database, search, git...）" value={mcpSearch} onChange={e => setMcpSearch(e.target.value)} onKeyDown={async e => {
                        if (e.key === 'Enter' && mcpSearch.trim()) {
                          setMcpDiscoverLoading(true);
                          setMcpDiscoverPage(1);
                          try {
                            const q = encodeURIComponent(mcpSearch.trim() + ' mcp server');
                            const res = await fetch(`https://api.github.com/search/repositories?q=${q}&sort=stars&order=desc&per_page=20&page=1`);
                            const data = await res.json();
                            setMcpDiscoverResults(data.items || []);
                          } catch (err: any) {
                            showToast('搜索失败: ' + err.message);
                          }
                          setMcpDiscoverLoading(false);
                        }
                      }} style={{flex:1,...inp}} />
                      <button className="btn-accent btn-sm" onClick={async () => {
                        if (!mcpSearch.trim()) return;
                        setMcpDiscoverLoading(true);
                        setMcpDiscoverPage(1);
                        try {
                          const q = encodeURIComponent(mcpSearch.trim() + ' mcp server');
                          const res = await fetch(`https://api.github.com/search/repositories?q=${q}&sort=stars&order=desc&per_page=20&page=1`);
                          const data = await res.json();
                          setMcpDiscoverResults(data.items || []);
                        } catch (err: any) {
                          showToast('搜索失败: ' + err.message);
                        }
                        setMcpDiscoverLoading(false);
                      }}>🔍 搜索</button>
                    </div>
                    {/* 搜索结果 */}
                    {mcpDiscoverLoading ? (
                      <div style={{textAlign:'center',padding:20,color:'var(--text2)'}}>搜索中...</div>
                    ) : mcpDiscoverResults.length === 0 ? (
                      <div style={{textAlign:'center',padding:20,color:'var(--text2)'}}>输入关键词搜索 GitHub 上的 MCP server</div>
                    ) : (
                      <div style={{maxHeight:240,overflowY:'auto'}}>
                        {mcpDiscoverResults.map((repo: any) => (
                          <div key={repo.id} style={{background:'var(--card)',borderRadius:8,padding:'10px 14px',marginBottom:6}}>
                            <div style={{display:'flex',justifyContent:'space-between',alignItems:'flex-start',gap:8}}>
                              <div style={{flex:1,minWidth:0}}>
                                <a href={repo.html_url} target="_blank" rel="noopener noreferrer" style={{color:'var(--cyan)',fontWeight:600,fontSize:13,textDecoration:'none',wordBreak:'break-all'}}>{repo.full_name}</a>
                                <div style={{fontSize:11,color:'var(--text2)',marginTop:2,overflow:'hidden',textOverflow:'ellipsis',whiteSpace:'nowrap'}}>{repo.description || '无描述'}</div>
                                <div style={{fontSize:10,color:'var(--text2)',marginTop:4}}>
                                  ⭐ {repo.stargazers_count.toLocaleString()} · 📅 {new Date(repo.pushed_at).toLocaleDateString()}
                                </div>
                              </div>
                              <button className="btn-sm btn-accent" style={{whiteSpace:'nowrap'}} onClick={() => {
                                const parts = repo.full_name.split('/');
                                const author = parts[0];
                                const name = parts[1];
                                setMcpEditing({
                                  id: name.toLowerCase().replace(/[^a-z0-9]/g, '-'),
                                  name: name,
                                  transport: 'stdio',
                                  command: 'npx',
                                  args: JSON.stringify(['-y', `@${author}/${name}`]),
                                  url: '',
                                  env: '',
                                  headers: '',
                                });
                              }}>+ 添加</button>
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                  </>
                )}
              </div>
            </div>
            <div className="modal-btns">
              <button className="btn-accent" onClick={() => setMcpEditing({id:'',name:'',transport:'stdio',command:'',args:'',url:'',env:'',headers:''})}>+ 手动添加</button>
              <button className="btn-sm" onClick={() => setMcpOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* 🚀 启动台弹窗 */}
      {agentOpen && (
        <div className="overlay" onClick={() => setAgentOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h3>🚀 Agent 启动台</h3>
            <div style={{margin:'12px 0'}}>
              <div className="skill-grid">
                {tools?.map(tool => {
                  const d = detectResults?.find(r => r.tool_id === tool.id);
                  const isInstalled = d?.installed ?? false;
                  const prov = providers?.find(p => p.id === tool.active_provider_id);
                  return (
                    <div key={tool.id} className={`skill-card ${isInstalled ? '' : 'missing'}`}>
                      <div className="skill-card-header">
                        <div className="skill-card-name">{tool.name}</div>
                        <span className={`skill-badge ${isInstalled ? 'ok' : 'no'}`}>{isInstalled ? t('switch.configured') : t('switch.notConfigured')}</span>
                      </div>
                      <div className="skill-card-desc">当前: {prov?.name || '未选择供应商'}</div>
                      <div className="skill-card-footer">
                        {isInstalled ? (
                          <button className="btn-accent btn-sm" onClick={async () => {
                            setAgentOpen(false);
                            setTerminalTool(tool.id);
                          }}>{t('modal.mcpStart')}</button>
                        ) : (
                          <button className="btn-sm" onClick={() => { setActiveTool(tool.id); setAgentOpen(false); }}>⬇ 前往下载</button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 📊 总览弹窗 */}
      {dashboardOpen && (
        <div className="overlay" onClick={() => setDashboardOpen(false)}>
          <div className="modal-box modal-lg" onClick={e => e.stopPropagation()}>
            <h3>📊 配置总览</h3>
            <div style={{margin:'12px 0',maxHeight:'70vh',overflowY:'auto'}}>
              <div className="dash-grid">
                {tools?.map(tool => {
                  const d = detectResults?.find(r => r.tool_id === tool.id);
                  const prov = providers?.find(p => p.id === tool.active_provider_id);
                  return (
                    <div key={tool.id} className={`dash-card ${d?.installed ? 'installed' : 'missing'}`} onClick={() => { setActiveTool(tool.id); setDashboardOpen(false); }}>
                      <div className="dash-header">
                        <div className="dash-name">{tool.name}</div>
                        {d?.installed ? <span className="dash-status ok">✓</span> : <span className="dash-status no">✗</span>}
                      </div>
                      <div className="dash-body">
                        <div className="dash-row"><span className="dash-label">供应商</span><span className="dash-value">{prov?.name || '-'}</span></div>
                        <div className="dash-row"><span className="dash-label">API Key</span><span className={`dash-value ${prov?.api_key ? 'ok' : 'no'}`}>{prov?.api_key ? t('switch.configured') : t('switch.notConfigured')}</span></div>
                        <div className="dash-row"><span className="dash-label">配置</span><span className="dash-value" style={{fontSize:10}}>{d?.config_dir || '-'}</span></div>
                      </div>
                    </div>
                  );
                })}
              </div>
              <div style={{marginTop:12,fontSize:11,color:'var(--text2)'}}>💡 点击卡片进入对应工具的 Provider 切换面板</div>
            </div>
          </div>
        </div>
      )}
      {terminalTool && (
        <Terminal
          toolId={terminalTool}
          toolName={tools.find(t => t.id === terminalTool)?.name || terminalTool}
          onClose={() => setTerminalTool(null)}
        />
      )}
      {/* 浮窗由 Rust log_skill_invoke 创建子窗口渲染 */}
      {toast && createPortal(
        <div className="toast">{toast}</div>,
        document.body
      )}

      {/* ── 自定义配置弹窗 ── */}
      {customConfigOpen && (
        <QuickConfigModal open={customConfigOpen} toolId={activeTool} initialTab="custom"
          onClose={() => setCustomConfigOpen(false)} onToast={showToast} />
      )}

      {/* ── 一键配置弹窗 ── */}
      {quickConfigOpen && (
        <div className="overlay" onClick={() => setQuickConfigOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:560}}>
            <h3>⚡ 一键配置</h3>
            <div style={{marginBottom:12,display:'flex',alignItems:'center',gap:8,background:'var(--card)',border:'1px solid var(--border)',borderRadius:8,padding:'8px 12px',flexWrap:'wrap'}}>
              <label style={{display:'flex',alignItems:'center',gap:8,cursor:'pointer',fontSize:13,fontWeight:600}}>
                <input type="checkbox" checked={!freePriority} onChange={e => handleFreePriority(!e.target.checked)} />
                使用自有 Key
              </label>
              <span style={{fontSize:11,color:'var(--text2)'}}>
                {freePriority ? '当前免费额度优先，一键配置已暂停（配置保留）；勾选即切回自有 Key' : '当前使用自有 Key；开启免费额度优先后自动停用'}
              </span>
            </div>
            <div style={{marginBottom:12,display:'flex',gap:8,flexWrap:'wrap',alignItems:'center'}}>
              <button
                disabled={fetchingAllModels}
                onClick={async () => {
                  setFetchingAllModels(true);
                  try {
                    const results = await invoke('fetch_all_provider_models') as any[];
                    let ok = 0, fail = 0;
                    const updated: Record<string, ModelCapability[]> = {};
                    for (const r of results) {
                      if (r.success && r.models.length > 0) {
                        ok++;
                        updated[r.provider_id] = r.models;
                      } else {
                        fail++;
                      }
                    }
                    if (ok > 0) setProviderModels(prev => ({...prev, ...updated}));
                    showToast(`模型拉取完成：${ok} 个成功${fail > 0 ? `，${fail} 个失败` : ''}`);
                  } catch(e: any) {
                    showToast('拉取失败: ' + (e?.message || e));
                  } finally {
                    setFetchingAllModels(false);
                  }
                }}
                style={{background: fetchingAllModels ? 'var(--card)' : 'linear-gradient(90deg,#00f0ff,#a855f7)', border:'none', color: fetchingAllModels ? 'var(--text2)' : '#000', padding:'6px 16px', borderRadius:6, cursor: fetchingAllModels ? 'not-allowed' : 'pointer', fontSize:13, fontWeight:600}}>
                {fetchingAllModels ? '⏳ 拉取中...' : '🚀 一键拉取所有模型'}
              </button>
              <span style={{fontSize:11,color:'var(--text2)'}}>遍历所有已配置 API Key 的 Provider，自动拉取模型列表</span>
            </div>
            <div style={{margin:'12px 0',maxHeight:'60vh',overflowY:'auto'}}>
              {qcProviders.length === 0 && (
                <div style={{padding:20,textAlign:'center',color:'var(--text2)'}}>暂无供应商，请在「供应商」中添加</div>
              )}
              {qcProviders.map(p => (
                <div key={p.id} style={{marginBottom:16,padding:'12px',background:'var(--bg2)',borderRadius:8,border:'1px solid var(--border)'}}>
                  <div style={{fontWeight:600,marginBottom:8,display:'flex',alignItems:'center',justifyContent:'space-between'}}>
                    <div style={{display:'flex',alignItems:'center',gap:6}}>
                      <span>{p.icon}</span> {p.name}
                      {p.api_key && <span style={{fontSize:11,color:'var(--cyan)',background:'var(--card)',padding:'1px 6px',borderRadius:4}}>{t('switch.configured')}</span>}
                    </div>
                    {/* 厂商 API 申请链接 */}
                    {(() => {
                      const linkMap: Record<string, string> = {
                        bytedance: 'https://console.volcengine.com/ark',
                        nvidia: 'https://build.nvidia.com',
                        siliconflow: 'https://siliconflow.cn',
                        deepseek: 'https://platform.deepseek.com',
                        openai: 'https://platform.openai.com',
                        anthropic: 'https://console.anthropic.com',
                        google: 'https://aistudio.google.com',
                        groq: 'https://console.groq.com',
                        mistral: 'https://console.mistral.ai',
                        qwen: 'https://dashscope.aliyun.com',
                        zhipu: 'https://open.bigmodel.cn',
                        baidu: 'https://cloud.baidu.com/doc/QIANFAN/index.html',
                        kimi: 'https://platform.moonshot.cn',
                        minimax: 'https://platform.minimaxi.com',
                        stepfun: 'https://platform.stepfun.com',
                        wenxin: 'https://cloud.baidu.com/doc/WENXINWORKSHOP/index.html',
                        hunyuan: 'https://console.cloud.tencent.com/hunyuan',
                        cohere: 'https://cohere.com',
                        ollama: 'https://ollama.ai',
                        openrouter: 'https://openrouter.ai',
                        'eake-api': 'https://api.eake.cn'
                      };
                      const url = linkMap[p.id];
                      return url ? (
                        <a href={url} target="_blank" rel="noopener noreferrer" 
                           style={{fontSize:11,color:'var(--accent)',textDecoration:'none',whiteSpace:'nowrap'}}>
                          申请 API Key →
                        </a>
                      ) : null;
                    })()}
                  </div>
                  <div style={{marginBottom:6}} onContextMenu={e => e.preventDefault()}>
                    <div style={{fontSize:11,color:'var(--text2)',marginBottom:3}}>API Key</div>
                    <div className="key-input-wrap">
                      <input type={showQcKeys[p.id] ? 'text' : 'password'} placeholder="sk-..."
                        value={qcEditing[p.id]?.api_key || ''}
                        onChange={e => setQcEditing(prev => ({...prev, [p.id]: {...prev[p.id], api_key: e.target.value}}))}
                        style={{...inp, fontSize:12}} />
                      <button className="key-toggle-btn"
                        onClick={() => setShowQcKeys(prev => ({...prev, [p.id]: !prev[p.id]}))}
                        title={showQcKeys[p.id] ? '隐藏' : '显示'}
                        style={{fontSize:10,padding:'3px 6px'}}>{showQcKeys[p.id] ? '👁' : '👁‍🗨'}</button>
                    </div>
                    <div className={`key-hint ${getKeyHint(p.id, qcEditing[p.id]?.api_key).type}`}
                      style={{marginBottom:0}}>{getKeyHint(p.id, qcEditing[p.id]?.api_key).text}</div>
                  </div>
                  <div style={{marginBottom:6}}>
                    <div style={{fontSize:11,color:'var(--text2)',marginBottom:3}}>API 地址</div>
                    <input placeholder="https://..." value={qcEditing[p.id]?.base_url || ''}
                      onChange={e => setQcEditing(prev => ({...prev, [p.id]: {...prev[p.id], base_url: e.target.value}}))}
                      style={{...inp, fontSize:12}} />
                  </div>
                  <div>
                    <div style={{fontSize:11,color:'var(--text2)',marginBottom:3}}>模型名称 <span style={{color:'var(--text3)'}}>(填 API Key 后点「刷新」拉取)</span></div>
                    {(() => {
                      const saved = qcEditing[p.id]?.model;
                      const fetched = providerModels[p.id] || [];
                      const hasSaved = saved && !isApiKeyLike(saved) && isChatCapable(saved) && !fetched.some(c => c.id === saved);
                      const options = hasSaved
                        ? [{id: saved, name: saved, function_calling: null as null}, ...fetched]
                        : fetched;
                      return (
                        <ModelDropdown
                          value={qcEditing[p.id]?.model || ''}
                          options={options}
                          onChange={id => setQcEditing(prev => ({...prev, [p.id]: {...prev[p.id], model: id}}))}
                          isApiKeyLike={isApiKeyLike}
                          getModelInfo={getModelInfo}
                          loading={!!loadingModels[p.id]}
                          onRefresh={async () => {
                            setLoadingModels(prev => ({...prev, [p.id]: true}));
                            try {
                              const models = await invoke('fetch_provider_models', { providerId: p.id }) as ModelCapability[];
                              setProviderModels(prev => ({...prev, [p.id]: models}));
                              showToast(`获取到 ${models.length} 个模型`);
                            } catch(e: any) {
                              showToast('刷新失败: ' + (e?.message || e));
                            } finally {
                              setLoadingModels(prev => ({...prev, [p.id]: false}));
                            }
                          }}
                          providerId={p.id}
                        />
                      );
                    })()}
                  </div>
                  <button className="btn-accent" style={{marginTop:8,width:'100%',fontSize:12,padding:'6px'}}
                    onClick={async () => {
                      const ed = qcEditing[p.id];
                      if (!ed.api_key.trim()) { showToast('API Key 不能为空'); return; }
                      try {
                        await invoke('set_provider_api_key', { providerId: p.id, apiKey: ed.api_key.trim() });
                        // 如果填写了模型名称，保存到 model_mapping
                        if (ed.model?.trim()) {
                          // 拦截 API Key 误存为模型名的操作
                          if (isApiKeyLike(ed.model)) {
                            showToast('❌ 模型名称看起来像 API Key，请先点「刷新」拉取真实模型列表');
                            return;
                          }
                          // 拦截不能聊天的模型（embedding/vision/视频生成/lite 等）
                          if (!isChatCapable(ed.model)) {
                            showToast('❌ 该模型不支持对话接口，请选择支持聊天的模型（如 doubao-seed-evolving）');
                            return;
                          }
                          console.log('Saving model:', p.id, ed.model.trim());
                          await invoke('set_provider_model', { providerId: p.id, modelName: ed.model.trim() });
                        }
                        showToast(`✅ ${p.name} 配置已保存`);
                        // 只刷新 providers 列表，不重置 qcEditing（保留用户输入的模型名称）
                        const refreshed = await invoke('get_providers') as Provider[];
                        setProviders(refreshed);
                      } catch(e: any) { 
                        console.error('Save failed:', e);
                        showToast('❌ 保存失败: ' + (e?.message || e)); 
                      }
                    }}>保存配置</button>
                </div>
              ))}



            </div>
            <div className="modal-btns">
              <button className="btn-sm" onClick={() => setQuickConfigOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

      {/* ── 一键切换弹窗 ── */}
      {quickSwitchOpen && (
        <div className="overlay" onClick={() => setQuickSwitchOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:480}}>
            <h3>🔄 一键切换</h3>
            <div style={{margin:'12px 0',maxHeight:'60vh',overflowY:'auto'}}>
              {tools.filter(tool => detectResults.find(d => d.tool_id === tool.id)?.installed).map(tool => {
                const d = detectResults.find(r => r.tool_id === tool.id);
                const current = providers.find(p => p.id === tool.active_provider_id);
                return (
                  <div key={tool.id} style={{marginBottom:12,padding:'10px 12px',background:'var(--bg2)',borderRadius:8,border:'1px solid var(--border)'}}>
                    <div style={{fontWeight:600,marginBottom:6,fontSize:13}}>{tool.name}</div>
                    <div style={{fontSize:11,color:'var(--text2)',marginBottom:4}}>
                      当前: {current ? <span style={{color:'var(--cyan)'}}>{current.name}</span> : <span style={{color:'#f87171'}}>未配置</span>}
                    </div>
                    <select value={qsSelected[tool.id] || ''}
                      onChange={e => setQsSelected(prev => ({...prev, [tool.id]: e.target.value}))}
                      style={{...inp, fontSize:12, marginBottom:6}}>
                      <option value="">-- 选择供应商 --</option>
                      {providers.map(p => (
                        <option key={p.id} value={p.id}>{p.name} {p.api_key ? '✓' : '✗'}</option>
                      ))}
                    </select>
                    <button className="btn-accent" style={{width:'100%',fontSize:12,padding:'5px'}}
                      disabled={!qsSelected[tool.id]}
                      onClick={async () => {
                        if (!qsSelected[tool.id]) return;
                        const pv = providers.find(p => p.id === qsSelected[tool.id]);
                        if (!pv?.api_key) { showToast(`❌ ${pv?.name} 尚未配置 API Key`); return; }
                        try {
                          await invoke('activate_provider_for_tool', { toolId: tool.id, providerId: qsSelected[tool.id] });
                          showToast(`✅ ${tool.name} → ${pv?.name}`);
                          await loadData();
                        } catch(e: any) { showToast('❌ 切换失败: ' + (e?.message || e)); }
                      }}>{t('switch.btn')}</button>
                  </div>
                );
              })}
              {tools.filter(tool => detectResults.find(d => d.tool_id === tool.id)?.installed).length === 0 && (
                <div style={{padding:20,textAlign:'center',color:'var(--text2)'}}>没有已安装的工具</div>
              )}
            </div>
            <div className="modal-btns">
              <button className="btn-sm" onClick={() => setQuickSwitchOpen(false)}>{t('common.close')}</button>
            </div>
          </div>
        </div>
      )}

    </div>
  );
}

/* ── 意见反馈弹窗 ── */
function FeedbackModal({ onClose }: { onClose: () => void }) {
  const [title, setTitle] = useState('');
  const [content, setContent] = useState('');
  const [contact, setContact] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [result, setResult] = useState<{ok: boolean, msg: string} | null>(null);

  const handleSubmit = async () => {
    if (!content.trim()) { setResult({ok:false, msg:'请填写反馈内容'}); return; }
    setSubmitting(true);
    try {
      const res = await fetch('https://agent.eake.cn/wp-json/wp/v2/comments', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'Authorization': 'Basic ' + btoa('eakecn:qjag 2LCM BB9r OTQz qPjj tDV2'),
        },
        body: JSON.stringify({
          post: 2177,
          author_name: 'GenHub 用户',
          author_email: contact || 'noreply@codexhub.cn',
          content: `${title ? `【${title}】

` : ''}${content}`,
        }),
      });
      if (res.ok) {
        setResult({ ok: true, msg: '感谢反馈！' });
        setTitle(''); setContent(''); setContact('');
      } else {
        const err = await res.json().catch(() => null);
        setResult({ ok: false, msg: `提交失败: ${err?.message || res.statusText}` });
      }
    } catch (e: any) {
      setResult({ ok: false, msg: '网络错误，请检查连接' });
    } finally {
      setSubmitting(false);
    }
  };

  return createPortal(
    <div className="overlay" onClick={onClose}>
      <div className="modal-box" onClick={e => e.stopPropagation()} style={{maxWidth:480}}>
        <h3>💬 反馈</h3>
        {result && (
          <div style={{
            padding:'8px 12px', borderRadius:6, marginBottom:12, fontSize:13,
            background: result.ok ? 'rgba(16,185,129,0.1)' : 'rgba(239,68,68,0.1)',
            color: result.ok ? '#10b981' : '#ef4444'
          }}>
            {result.msg}
          </div>
        )}
        <div style={{marginBottom:12}}>
          <div style={{fontSize:12, color:'var(--text2)', marginBottom:4}}>标题（可选）</div>
          <input value={title} onChange={e => setTitle(e.target.value)}
            style={{
              padding:'8px 10px', borderRadius:6, border:'1px solid var(--border)',
              background:'var(--card)', color:'var(--text)', fontSize:13, width:'100%'
            }} placeholder="简要描述" />
        </div>
        <div style={{marginBottom:12}}>
          <div style={{fontSize:12, color:'var(--text2)', marginBottom:4}}>内容 *</div>
          <textarea value={content} onChange={e => setContent(e.target.value)}
            style={{
              padding:'8px 10px', borderRadius:6, border:'1px solid var(--border)',
              background:'var(--card)', color:'var(--text)', fontSize:13, width:'100%',
              minHeight:120, resize:'vertical', fontFamily:'inherit'
            }} placeholder="请详细描述您的问题或建议..." />
        </div>
        <div style={{marginBottom:16}}>
          <div style={{fontSize:12, color:'var(--text2)', marginBottom:4}}>联系方式（可选）</div>
          <input value={contact} onChange={e => setContact(e.target.value)}
            style={{
              padding:'8px 10px', borderRadius:6, border:'1px solid var(--border)',
              background:'var(--card)', color:'var(--text)', fontSize:13, width:'100%'
            }} placeholder="邮箱/微信（方便我们联系您）" />
        </div>
        <div className="modal-btns">
          <button className="btn-sm" onClick={onClose}>取消</button>
          <button className="btn-accent" onClick={handleSubmit} disabled={submitting || !content.trim()}>
            {submitting ? '提交中...' : '提交反馈'}
          </button>
        </div>
      </div>
    </div>,
    document.body
  );
}

export default App;
