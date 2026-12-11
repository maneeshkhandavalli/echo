import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import { ErrorBoundary } from "./app/ErrorBoundary";
import { EchoProvider } from "./state/EchoProvider";
import "./styles/global.css";

const root = document.getElementById("root");
if (!root) throw new Error("missing #root");

createRoot(root).render(
  <StrictMode>
    <ErrorBoundary>
      <EchoProvider fallback={null}>
        <App />
      </EchoProvider>
    </ErrorBoundary>
  </StrictMode>,
);
