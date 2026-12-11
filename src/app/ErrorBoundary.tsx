import { Component, type ErrorInfo, type ReactNode } from "react";
import { api } from "../lib/api";

interface State {
  error: Error | null;
}

/**
 * Keeps a rendering bug from leaving a blank window. Dictation itself runs in
 * the backend and keeps working regardless; this only affects the UI.
 */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("Echo UI error", error, info.componentStack);
    void api.frontendReady();
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div style={{ padding: 32, fontSize: 13 }}>
        <h1 style={{ fontSize: 16, margin: "0 0 8px" }}>Something went wrong in Echo's window</h1>
        <p style={{ margin: "0 0 12px", color: "var(--text-muted)" }}>
          Dictation keeps working in the background. Reloading the window usually fixes this.
        </p>
        <pre className="selectable" style={{ whiteSpace: "pre-wrap", fontSize: 12, color: "var(--red)" }}>
          {error.message}
          {"\n"}
          {error.stack}
        </pre>
        <button type="button" onClick={() => window.location.reload()}>
          Reload
        </button>
      </div>
    );
  }
}
