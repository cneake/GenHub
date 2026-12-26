import React from 'react';

interface ErrorBoundaryProps {
  children: React.ReactNode;
  fallback?: React.ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  error?: Error;
  errorInfo?: React.ErrorInfo;
}

/**
 * ErrorBoundary - 捕获子组件树中的 JavaScript 错误，防止整个应用白屏崩溃。
 *
 * 用法：
 * <ErrorBoundary>
 *   <ChatMain />
 * </ErrorBoundary>
 */
export default class ErrorBoundary extends React.Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false };
  }

  static getDerivedStateFromError(error: Error): Partial<ErrorBoundaryState> {
    return { hasError: true, error };
  }

  componentDidCatch(error: Error, errorInfo: React.ErrorInfo) {
    console.error('[ErrorBoundary] Caught error:', error, errorInfo);
    this.setState({ errorInfo });
  }

  handleReload = () => {
    this.setState({ hasError: false, error: undefined, errorInfo: undefined });
    window.location.reload();
  };

  render() {
    if (this.state.hasError) {
      if (this.props.fallback) {
        return this.props.fallback;
      }

      return (
        <div style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          minHeight: 300,
          padding: 24,
          gap: 12,
          color: 'var(--text)',
          background: 'var(--bg)',
          borderRadius: 12,
        }}>
          <div style={{ fontSize: 32 }}>⚠️</div>
          <h3 style={{ margin: 0, fontSize: 16 }}>组件渲染出错</h3>
          <p style={{ margin: 0, fontSize: 12, color: 'var(--text3)', maxWidth: 400, textAlign: 'center' }}>
            {this.state.error?.message || '未知错误'}
          </p>
          {this.state.errorInfo?.componentStack && (
            <details style={{ fontSize: 10, color: 'var(--text3)', maxWidth: 500, overflow: 'auto' }}>
              <summary style={{ cursor: 'pointer', marginBottom: 8 }}>错误堆栈</summary>
              <pre style={{ whiteSpace: 'pre-wrap', wordBreak: 'break-all' }}>
                {this.state.errorInfo.componentStack}
              </pre>
            </details>
          )}
          <button
            onClick={this.handleReload}
            style={{
              padding: '8px 20px',
              fontSize: 13,
              borderRadius: 6,
              border: '1px solid var(--border)',
              background: 'var(--card)',
              color: 'var(--accent)',
              cursor: 'pointer',
            }}
          >
            重新加载
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}
