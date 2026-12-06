import React from "react";
import ReactDOM from "react-dom/client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, errorText, notify } from "./api";
import App from "./App";
import ErrorBoundary from "./components/ErrorBoundary";
import "./styles.css";

import { initTheme } from "./theme";

initTheme();

// I link nelle note AI e nella chat si aprono nel browser: seguirli nella webview
// sostituirebbe l'app con la pagina, senza modo di tornare indietro.
document.addEventListener("click", (e) => {
  const a = (e.target as HTMLElement | null)?.closest?.("a[href]") as HTMLAnchorElement | null;
  if (!a) return;
  e.preventDefault();
  // dentro l'editor il click serve a posizionare il cursore: il link si apre con ⌘+click
  if (a.closest(".ProseMirror[contenteditable='true']") && !e.metaKey && !e.ctrlKey) return;
  const href = a.getAttribute("href") ?? "";
  if (/^(https?:|mailto:)/i.test(href)) openUrl(href).catch(() => {});
  // un allegato della nota si apre con l'app predefinita per quel tipo di file
  else if (href.startsWith("attachments/")) api.openAttachment(href).catch((err) => notify(errorText(err)));
});

window.addEventListener("error", (e) => {
  api.logError(`${e.message} (${e.filename}:${e.lineno})`);
});
window.addEventListener("unhandledrejection", (e) => {
  api.logError(`promise: ${String(e.reason)}`);
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </React.StrictMode>,
);
