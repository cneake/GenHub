import React, { useState, useEffect, useRef, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import codexhubAvatar from '../assets/codexhub-avatar.svg';
import hermesAvatar from '../assets/hermes-avatar.png';
import './ChatMain.css';

const TOOL_AVATARS: Record<string, string> = {
  'hermes-agent': hermesAvatar,
  'openclaw': '/icons/openclaw.png',
  'claude-code': '/icons/claude-code.png',
  'codex': '/icons/codex.png',
  'gemini-cli': '/icons/gemini-cli.png',
  'opencode': '/icons/opencode.png',
};

interface AgentMessage {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: number;
}

interface Props {
  toolId: string;
  toolName?: string;
  onToast: (msg: string) => void;
  onBack?: () => void;
  user?: { id: number; name: string; avatar_url?: string } | null;
  initialMessage?: string;
}

export default function AgentChatView({ toolId, toolName, onToast, onBack, user, initialMessage }: Props) {
  const [messages, setMessages] = useState<AgentMessage[]>([]);
  const [input, setInput] = useState('');
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [status, setStatus] = useState<'idle' | 'starting' | 'running' | 'stopped' | 'error'>('idle');
  const [statusMsg, setStatusMsg] = useState('');
  const [isThinking, setIsThinking] = useState(false);
  const [streamingText, setStreamingText] = useState('');
  const [agentAvailable, setAgentAvailable] = useState<boolean | null>(null); // null = checking
  const messagesEndRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const unlistenRef = useRef<UnlistenFn[]>([]);
  const streamingMsgIdRef = useRef<string | null>(null);
  const initialSentRef = useRef(false);

  // Check if Agent CLI is available
  useEffect(() => {
    invoke<boolean>('agent_chat_check', { toolId }).then(ok => {
      setAgentAvailable(ok);
      if (!ok) {
        const names: Record<string, string> = {
          'claude-code': 'claude', 'codex': 'codex', 'gemini-cli': 'gemini',
          'opencode': 'opencode', 'openclaw': 'openclaw', 'hermes-agent': 'hermes',
        };
        setStatusMsg(`${names[toolId] || toolId} 未安装或不在 PATH 中`);
      }
    }).catch(() => setAgentAvailable(false));
  }, [toolId]);

  // Scroll to bottom
  const scrollToBottom = useCallback(() => {
    setTimeout(() => {
      messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
    }, 50);
  }, []);

  useEffect(() => { scrollToBottom(); }, [messages, streamingText, scrollToBottom]);

  // Setup event listeners
  useEffect(() => {
    const setup = async () => {
      const unlistens: UnlistenFn[] = [];

      unlistens.push(await listen<{ session_id: string; token: string; tool_id: string }>('agent_chat_token', (ev) => {
        if (ev.payload.tool_id === toolId) {
          setStreamingText(prev => prev + ev.payload.token);
          setIsThinking(true);
        }
      }));

      unlistens.push(await listen<{ session_id: string; full_text: string; tool_id: string }>('agent_chat_done', (ev) => {
        if (ev.payload.tool_id === toolId) {
          const full = ev.payload.full_text;
          setStreamingText('');
          setIsThinking(false);

          if (streamingMsgIdRef.current && full) {
            setMessages(prev => prev.map(m =>
              m.id === streamingMsgIdRef.current
                ? { ...m, content: full }
                : m
            ));
          } else if (full) {
            const msg: AgentMessage = {
              id: `asst_${Date.now()}`,
              role: 'assistant',
              content: full,
              timestamp: Date.now(),
            };
            setMessages(prev => [...prev, msg]);
          }
          streamingMsgIdRef.current = null;
          scrollToBottom();
        }
      }));

      unlistens.push(await listen<{ session_id: string; tool_id: string; status: string; message: string }>('agent_chat_status', (ev) => {
        if (ev.payload.tool_id === toolId) {
          const s = ev.payload.status;
          if (s === 'running') {
            setStatus('running');
            setStatusMsg(ev.payload.message);
            setSessionId(ev.payload.session_id);
          } else if (s === 'stopped') {
            setStatus('stopped');
            setStatusMsg(ev.payload.message);
            setIsThinking(false);
            setStreamingText('');
            setSessionId(null);
          }
          onToast(ev.payload.message);
        }
      }));

      unlistenRef.current = unlistens;
    };

    setup();
    return () => {
      unlistenRef.current.forEach(fn => fn());
    };
  }, [toolId, onToast, scrollToBottom]);

  // Auto-start agent and send initialMessage
  useEffect(() => {
    if (initialMessage && agentAvailable && !initialSentRef.current && status === 'idle') {
      initialSentRef.current = true;
      handleStart();
    }
  }, [initialMessage, agentAvailable, status]);

  // Auto-send initialMessage once agent is running
  const prevStatusRef = useRef(status);
  useEffect(() => {
    if (initialMessage && status === 'running' && prevStatusRef.current !== 'running' && sessionId) {
      // Small delay for agent to fully initialize
      const t = setTimeout(async () => {
        const userMsg: AgentMessage = {
          id: `usr_${Date.now()}`,
          role: 'user',
          content: initialMessage,
          timestamp: Date.now(),
        };
        setMessages([userMsg]);
        setIsThinking(true);

        const placeholderId = `asst_${Date.now() + 1}`;
        const placeholder: AgentMessage = {
          id: placeholderId,
          role: 'assistant',
          content: '',
          timestamp: Date.now(),
        };
        setMessages(prev => [...prev, placeholder]);
        streamingMsgIdRef.current = placeholderId;
        setStreamingText('');

        try {
          await invoke('agent_chat_send', { sessionId, message: initialMessage });
        } catch (e: any) {
          onToast(`发送失败: ${e}`);
          setIsThinking(false);
        }
      }, 500);
      return () => clearTimeout(t);
    }
    prevStatusRef.current = status;
  }, [status, sessionId, initialMessage, onToast]);

  // Start agent
  const handleStart = async () => {
    setStatus('starting');
    setStatusMsg('正在启动 Agent...');
    setMessages([]);
    setStreamingText('');
    try {
      const sid = await invoke<string>('agent_chat_start', { toolId, cwd: null });
      setSessionId(sid);
      // Status will be updated by event listener
    } catch (e: any) {
      setStatus('error');
      setStatusMsg(String(e));
      onToast(`启动失败: ${e}`);
    }
  };

  // Stop agent
  const handleStop = async () => {
    if (!sessionId) return;
    try {
      await invoke('agent_chat_stop', { sessionId });
    } catch (e: any) {
      onToast(`停止失败: ${e}`);
    }
    setStatus('idle');
    setStatusMsg('');
    setSessionId(null);
    setIsThinking(false);
    setStreamingText('');
  };

  // Send message
  const handleSend = async () => {
    const text = input.trim();
    if (!text || !sessionId || status !== 'running') return;

    // If still thinking from previous round, warn
    if (isThinking) {
      onToast('Agent 正在思考中，请等待...');
      return;
    }

    const userMsg: AgentMessage = {
      id: `usr_${Date.now()}`,
      role: 'user',
      content: text,
      timestamp: Date.now(),
    };
    setMessages(prev => [...prev, userMsg]);
    setInput('');

    // Create a placeholder for the streaming response
    const placeholderId = `asst_${Date.now() + 1}`;
    const placeholder: AgentMessage = {
      id: placeholderId,
      role: 'assistant',
      content: '',
      timestamp: Date.now(),
    };
    setMessages(prev => [...prev, placeholder]);
    streamingMsgIdRef.current = placeholderId;
    setStreamingText('');
    setIsThinking(true);

    try {
      await invoke('agent_chat_send', { sessionId, message: text });
    } catch (e: any) {
      onToast(`发送失败: ${e}`);
      // Remove placeholder
      setMessages(prev => prev.filter(m => m.id !== placeholderId));
      streamingMsgIdRef.current = null;
      setIsThinking(false);
    }
  };

  // Handle Enter key
  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  };

  const formatTime = (ts: number) => {
    const d = new Date(ts);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  };

  const handleCopy = (text: string) => {
    navigator.clipboard.writeText(text);
    onToast('已复制');
  };

  const displayName = toolName || toolId;
  const avatarSrc = TOOL_AVATARS[toolId] || codexhubAvatar;

  return (
    <div className="cm-wrap" style={{ display: 'flex', flexDirection: 'column', height: '100%' }}>
      {/* Header */}
      <div className="cm-topbar" style={{ display: 'flex', alignItems: 'center', gap: 10, padding: '10px 16px', borderBottom: '1px solid var(--border2)', flexShrink: 0 }}>
        {onBack && (
          <button className="cm-icon-btn" onClick={onBack} title="返回">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <polyline points="15 18 9 12 15 6"/>
            </svg>
          </button>
        )}
        <div className="cm-msg-avatar assistant-avatar" style={{ width: 28, height: 28 }}>
          <img src={avatarSrc} alt={displayName} />
        </div>
        <div style={{ flex: 1 }}>
          <div style={{ fontSize: 14, fontWeight: 600 }}>{displayName} · 真实 Agent</div>
          <div style={{ fontSize: 11, color: status === 'running' ? '#22c55e' : status === 'error' ? '#ef4444' : 'var(--text3)' }}>
            {status === 'running' ? `🟢 ${statusMsg || '运行中'}` :
             status === 'starting' ? '🟡 启动中...' :
             status === 'error' ? `🔴 ${statusMsg}` :
             status === 'stopped' ? '⚫ 已停止' :
             agentAvailable === null ? '⏳ 检测中...' :
             agentAvailable === false ? `⚠️ ${statusMsg || 'Agent 未安装'}` :
             '⚪ 未启动'}
          </div>
        </div>

        {/* Control buttons */}
        {status === 'idle' && agentAvailable && (
          <button className="btn-accent" style={{ padding: '6px 14px', fontSize: 12 }} onClick={handleStart}>
            ▶ 启动 Agent
          </button>
        )}
        {(status === 'running' || status === 'starting') && (
          <button className="btn-danger" style={{ padding: '6px 14px', fontSize: 12 }} onClick={handleStop}>
            ⏹ 停止
          </button>
        )}
        {status === 'stopped' && (
          <button className="btn-accent" style={{ padding: '6px 14px', fontSize: 12 }} onClick={handleStart}>
            ↻ 重新启动
          </button>
        )}
        {status === 'error' && (
          <button className="btn-accent" style={{ padding: '6px 14px', fontSize: 12 }} onClick={handleStart}>
            ↻ 重试
          </button>
        )}
      </div>

      {/* Messages */}
      <div className="cm-messages" style={{ flex: 1, overflowY: 'auto' }}>
        {status === 'idle' && messages.length === 0 && (
          <div className="cm-empty" style={{ textAlign: 'center', padding: '60px 20px' }}>
            <div style={{ fontSize: 48, marginBottom: 16 }}>🤖</div>
            <div style={{ fontSize: 16, fontWeight: 600, marginBottom: 8 }}>
              真实 Agent 对话模式
            </div>
            <div style={{ fontSize: 13, color: 'var(--text3)', lineHeight: 1.6, maxWidth: 400, margin: '0 auto' }}>
              直接与 {displayName} CLI 对话，Agent 使用其自己的 skills、memory 和 system prompt。<br/>
              点击上方「启动 Agent」开始。
            </div>
          </div>
        )}

        {status === 'starting' && (
          <div className="cm-empty" style={{ textAlign: 'center', padding: '60px 20px' }}>
            <div style={{ fontSize: 24, marginBottom: 12 }}>⏳</div>
            <div>正在启动 {displayName}...</div>
          </div>
        )}

        {messages.map(msg => (
          <div key={msg.id} className={`cm-message ${msg.role}`}>
            <div className="cm-msg-row">
              <div className={`cm-msg-avatar ${msg.role === 'assistant' ? 'assistant-avatar' : 'user-avatar'}`}>
                {msg.role === 'user'
                  ? (user?.avatar_url
                    ? <img src={user.avatar_url} alt={user.name} onError={(e) => { const t = e.target as HTMLImageElement; t.style.display = 'none'; }} />
                    : null)
                  : <img src={avatarSrc} alt={displayName} />}
                {msg.role === 'user' && <span className="cm-user-initial" style={{ display: user?.avatar_url ? 'none' : 'flex' }}>{user?.name?.charAt(0)?.toUpperCase() || '?'}</span>}
              </div>
              <div className="cm-msg-wrap">
                <div className="cm-msg-body">
                  <div className="cm-msg-content">
                    {msg.role === 'assistant' && msg.content ? (
                      <ReactMarkdown remarkPlugins={[remarkGfm]}>
                        {msg.content}
                      </ReactMarkdown>
                    ) : msg.role === 'assistant' && !msg.content && isThinking && msg.id === streamingMsgIdRef.current && streamingText ? (
                      <ReactMarkdown remarkPlugins={[remarkGfm]}>
                        {streamingText}
                      </ReactMarkdown>
                    ) : (
                      <span>{msg.content}</span>
                    )}
                  </div>
                  <div className="cm-msg-meta">
                    <span className="cm-msg-time">{formatTime(msg.timestamp)}</span>
                  </div>
                </div>
                {msg.content && (
                  <div className="cm-msg-actions">
                    <button className="cm-icon-btn" onClick={() => handleCopy(msg.content)} title="复制">
                      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
                    </button>
                  </div>
                )}
              </div>
            </div>
          </div>
        ))}

        {/* Thinking indicator */}
        {isThinking && !streamingText && !streamingMsgIdRef.current && (
          <div className="cm-message assistant">
            <div className="cm-msg-row">
              <div className="cm-msg-avatar assistant-avatar">
                <img src={avatarSrc} alt={displayName} />
              </div>
              <div className="cm-msg-body">
                <div className="cm-thinking">
                  <span className="cm-thinking-text">Agent 思考中...</span>
                  <span className="cm-thinking-dots"><i></i><i></i><i></i></span>
                </div>
              </div>
            </div>
          </div>
        )}

        <div ref={messagesEndRef} />
      </div>

      {/* Input */}
      {status === 'running' && (
        <div className="cm-input-wrap" style={{ flexShrink: 0, borderTop: '1px solid var(--border2)', padding: '10px 16px' }}>
          <div className="cm-input-row">
            <textarea
              ref={textareaRef}
              className="cm-input"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={handleKeyDown}
              placeholder={`向 ${displayName} 发送消息... (Enter 发送, Shift+Enter 换行)`}
              rows={1}
              disabled={isThinking}
              style={{
                flex: 1,
                resize: 'none',
                padding: '10px 14px',
                borderRadius: 8,
                border: '1px solid var(--border2)',
                background: 'var(--bg2)',
                color: 'var(--text1)',
                fontSize: 14,
                lineHeight: 1.5,
                fontFamily: 'inherit',
              }}
            />
            <button
              className="btn-accent"
              onClick={handleSend}
              disabled={!input.trim() || isThinking}
              style={{
                padding: '10px 18px',
                borderRadius: 8,
                fontSize: 14,
                fontWeight: 600,
                marginLeft: 8,
                opacity: (!input.trim() || isThinking) ? 0.5 : 1,
              }}
            >
              发送
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
