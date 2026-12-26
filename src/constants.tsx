// Shared constants for GenHub
import React from 'react';

/* ── 环境检测页兜底：这5个工具永远显示安装按钮 ── */
export const MISSING_TOOLS_CONFIG = [
  { id: 'claude-desktop', name: 'Claude Desktop', type: 'download' as const, url: 'https://claude.com/download' },
  { id: 'codex', name: 'Codex', type: 'npm' as const, pkg: '@openai/codex' },
  { id: 'gemini-cli', name: 'Gemini CLI', type: 'npm' as const, pkg: '@google/gemini-cli' },
  { id: 'opencode', name: 'OpenCode', type: 'npm' as const, pkg: 'opencode-ai' },
  { id: 'qoder-cli', name: 'Qoder CLI', type: 'npm' as const, pkg: '@qoder-ai/qodercli' },
];

/* ── 工具 Logo（顶部工具栏用，带白色圆角边框）── */
export const TOOL_LOGOS: Record<string, React.ReactElement> = {
  'claude-code': <img src="/icons/claude-code.png" alt="Claude Code" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'claude-desktop': <img src="/icons/claude-desktop.png" alt="Claude Desktop" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'codex':       <img src="/icons/codex.png" alt="Codex" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'gemini-cli':  <img src="/icons/gemini-cli.png" alt="Gemini CLI" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'opencode':    <img src="/icons/opencode.png" alt="OpenCode" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'deepseek-cli': <img src="/icons/deepseek-cli.png" alt="DeepSeek CLI" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'openclaw':    <img src="/icons/openclaw.png" alt="OpenClaw" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'hermes-agent':<img src="/icons/hermes.png" alt="Hermes Agent" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'qoder-cli':   <img src="/icons/qoder.png" alt="Qoder CLI" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
  'grok-build':  <img src="/icons/grok-build.png" alt="Grok Build" width="24" height="24" style={{borderRadius: 6, background: '#fff', padding: 2}} />,
};

/* ── Provider Logo(厂商真实图标) ── */
export const PROVIDER_LOGOS: Record<string, React.ReactElement> = {
  'eake-api':   <div style={{width:20,height:20,borderRadius:4,background:'linear-gradient(135deg,#00f0ff,#a855f7)',display:'flex',alignItems:'center',justifyContent:'center',color:'#fff',fontSize:12,fontWeight:'bold'}}>E</div>,
  deepseek:    <img src="/logos/deepseek.svg" alt="DeepSeek" width="20" height="20" style={{borderRadius:4}} />,
  zhipu:       <img src="/logos/zhipu.svg" alt="智谱GLM" width="20" height="20" style={{borderRadius:4}} />,
  minimax:     <img src="/logos/minimax.svg" alt="MiniMax" width="20" height="20" style={{borderRadius:4}} />,
  kimi:        <img src="/logos/kimi.svg" alt="Kimi" width="20" height="20" style={{borderRadius:4}} />,
  bytedance:   <img src="/logos/doubao.svg" alt="火山引擎" width="20" height="20" style={{borderRadius:4}} />,
  siliconflow: <img src="/logos/siliconflow.svg" alt="硅基流动" width="20" height="20" style={{borderRadius:4}} />,
  qwen:        <img src="/logos/qwen.svg" alt="通义千问" width="20" height="20" style={{borderRadius:4}} />,
  wenxin:      <img src="/logos/wenxin.svg" alt="文心一言" width="20" height="20" style={{borderRadius:4}} />,
  hunyuan:     <img src="/logos/tencent.svg" alt="混元" width="20" height="20" style={{borderRadius:4}} />,
  stepfun:     <img src="/logos/stepfun.svg" alt="阶跃星辰" width="20" height="20" style={{borderRadius:4}} />,
  baidu:       <img src="/logos/baidu.svg" alt="百度千帆" width="20" height="20" style={{borderRadius:4}} />,
  openai:      <img src="/logos/openai.svg" alt="OpenAI" width="20" height="20" style={{borderRadius:4}} />,
  anthropic:   <img src="/logos/anthropic.svg" alt="Anthropic" width="20" height="20" style={{borderRadius:4}} />,
  google:      <img src="/logos/google.svg" alt="Google" width="20" height="20" style={{borderRadius:4}} />,
  mistral:     <img src="/logos/mistral.svg" alt="Mistral AI" width="20" height="20" style={{borderRadius:4}} />,
  groq:        <img src="/logos/nvidia.svg" alt="Groq" width="20" height="20" style={{borderRadius:4}} />,
  cohere:      <img src="/logos/cohere.svg" alt="Cohere" width="20" height="20" style={{borderRadius:4}} />,
  openrouter:  <img src="/logos/openrouter.svg" alt="OpenRouter" width="20" height="20" style={{borderRadius:4}} />,
  ollama:      <img src="/logos/ollama.svg" alt="Ollama" width="20" height="20" style={{borderRadius:4}} />,
};

/* ── 厂商配色(用于 Provider 卡片顶部色条)── */
export const PROVIDER_BRAND: Record<string, { bg: string; fg: string }> = {
  'eake-api': { bg: 'linear-gradient(135deg, #00f0ff, #a855f7)', fg: '#ffffff' },
  deepseek:   { bg: '#4B5BD6', fg: '#ffffff' },
  'zhipu-glm': { bg: '#7B3FE4', fg: '#ffffff' },
  minimax:    { bg: '#FF6B35', fg: '#ffffff' },
  kimi:       { bg: '#FF2D55', fg: '#ffffff' },
  huoshan:    { bg: '#FF4D4D', fg: '#ffffff' },
  siliconflow:{ bg: '#6366F1', fg: '#ffffff' },
  doubao:     { bg: '#FF9500', fg: '#ffffff' },
  chatglm:    { bg: '#6B3FE4', fg: '#ffffff' },
  qwen:       { bg: '#FF6B9D', fg: '#ffffff' },
  wenxin:     { bg: '#00C853', fg: '#ffffff' },
  hunyuan:    { bg: '#FF5722', fg: '#ffffff' },
  baidu:      { bg: '#2932E1', fg: '#ffffff' },
  stepfun:    { bg: '#00BFFF', fg: '#ffffff' },
  openai:     { bg: '#10A37F', fg: '#ffffff' },
  anthropic:  { bg: '#CC785C', fg: '#ffffff' },
  google:     { bg: '#4285F4', fg: '#ffffff' },
  cohere:     { bg: '#E53A00', fg: '#ffffff' },
  mistral:    { bg: '#FF6B35', fg: '#ffffff' },
  ollama:     { bg: '#FFFFFF', fg: '#000000' },
  openrouter: { bg: '#33C6F4', fg: '#ffffff' },
  groq:       { bg: '#E53A00', fg: '#ffffff' },
};

/* ── MCP 预设模板 ── */
export const MCP_PRESETS = [
  { id:'everything', name:'Everything', category:'测试', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-everything"]', desc:'官方测试服务器，包含 prompts/resources/tools 示例' },
  { id:'fetch', name:'Fetch', category:'网络', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-fetch"]', desc:'抓取网页内容并转换为 LLM 友好格式' },
  { id:'filesystem', name:'Filesystem', category:'本地', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-filesystem","C:\\Users\\Administrator\\Documents"]', desc:'文件系统操作（读/写/搜索）' },
  { id:'git', name:'Git', category:'开发', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-git"]', desc:'Git 仓库读取、搜索、操作' },
  { id:'memory', name:'Memory', category:'记忆', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-memory"]', desc:'知识图谱持久化记忆系统' },
  { id:'sequentialthinking', name:'Sequential Thinking', category:'推理', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-sequential-thinking"]', desc:'动态反思式问题求解' },
  { id:'time', name:'Time', category:'工具', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-time"]', desc:'时区和时间转换' },
  { id:'brave-search', name:'Brave Search', category:'搜索', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-brave-search"]', env:'{"BRAVE_API_KEY":"xxx"}', desc:'Brave 搜索 API（需申请 Key）' },
  { id:'github', name:'GitHub', category:'开发', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-github"]', env:'{"GITHUB_TOKEN":"xxx"}', desc:'GitHub API：仓库管理、PR、Issues（需 Token）' },
  { id:'postgres', name:'PostgreSQL', category:'数据库', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-postgres","postgresql://user:pass@localhost/db"]', desc:'PostgreSQL 只读访问 + Schema 检查' },
  { id:'puppeteer', name:'Puppeteer', category:'浏览器', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-puppeteer"]', desc:'浏览器自动化和网页抓取' },
  { id:'sqlite', name:'SQLite', category:'数据库', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-sqlite","/tmp/test.db"]', desc:'SQLite 数据库交互' },
  { id:'1mcp-agent', name:'1mcp Agent', category:'聚合', transport:'stdio', command:'npx', args:'["-y","1mcp-agent"]', desc:'聚合多个 MCP server 到一个接口' },
  { id:'a2asearch', name:'A2A Search', category:'发现', transport:'stdio', command:'npx', args:'["-y","a2asearch-mcp"]', desc:'搜索 4800+ MCP servers / agents / skills' },
  { id:'forage', name:'Forage', category:'发现', transport:'stdio', command:'npx', args:'["-y","@isaac-levine/forage"]', desc:'自动发现并安装 MCP servers' },
  { id:'depwire', name:'Depwire', category:'开发', transport:'stdio', command:'npx', args:'["-y","depwire"]', desc:'依赖图分析 + 15 个 AI 编码工具' },
  { id:'cortex', name:'Cortex', category:'知识', transport:'stdio', command:'npx', args:'["-y","@gzoonet/cortex"]', desc:'本地知识图谱（监控项目文件）' },
  { id:'proposalcraft', name:'ProposalCraft', category:'办公', transport:'stdio', command:'npx', args:'["-y","github:jabbawocky/proposalcraft"]', desc:'根据历史提案自动生成新提案草稿' },
  { id:'deepseek', name:'DeepSeek', category:'LLM', transport:'stdio', command:'npx', args:'["-y","@arikusi/deepseek-mcp-server"]', env:'{"DEEPSEEK_API_KEY":"xxx"}', desc:'DeepSeek 模型接口' },
  { id:'ollama-bridge', name:'Ollama Bridge', category:'LLM', transport:'stdio', command:'npx', args:'["-y","@jaspertvdm/mcp-server-ollama-bridge"]', desc:'本地 Ollama 模型桥接（Llama/Mistral/Qwen）' },
  { id:'openai-bridge', name:'OpenAI Bridge', category:'LLM', transport:'stdio', command:'npx', args:'["-y","@jaspertvdm/mcp-server-openai-bridge"]', env:'{"OPENAI_API_KEY":"xxx"}', desc:'GPT-4/GPT-4o 桥接' },
  { id:'gemini-bridge', name:'Gemini Bridge', category:'LLM', transport:'stdio', command:'npx', args:'["-y","@jaspertvdm/mcp-server-gemini-bridge"]', env:'{"GOOGLE_API_KEY":"xxx"}', desc:'Google Gemini 模型桥接' },
  { id:'exa', name:'Exa Search', category:'搜索', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-exa"]', env:'{"EXA_API_KEY":"xxx"}', desc:'AI 原生搜索引擎' },
  { id:'slack', name:'Slack', category:'通讯', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-slack"]', env:'{"SLACK_BOT_TOKEN":"xxx","SLACK_TEAM_ID":"xxx"}', desc:'Slack 频道管理和消息' },
  { id:'google-drive', name:'Google Drive', category:'云盘', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-gdrive"]', desc:'Google Drive 文件访问和搜索' },
  { id:'redis', name:'Redis', category:'数据库', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-redis","redis://localhost:6379"]', desc:'Redis 键值存储交互' },
  { id:'context7', name:'Context7', category:'记忆', transport:'stdio', command:'npx', args:'["-y","@modelcontextprotocol/server-context7"]', desc:'上下文记忆管理' },
];

/* ── 版本号比较(逐段数字比较,返回正数表示 v1 > v2)── */
export const compareVersions = (a: string, b: string): number => {
  const na = (a || '').replace(/^v/i,'').split('.').map(Number);
  const nb = (b || '').replace(/^v/i,'').split('.').map(Number);
  for (let i = 0; i < Math.max(na.length, nb.length); i++) {
    const xa = na[i] || 0;
    const xb = nb[i] || 0;
    if (xa !== xb) return xa - xb;
  }
  return 0;
};
