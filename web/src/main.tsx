import React from "react";
import { createRoot } from "react-dom/client";
import { autoMountSupportWidget } from "@forkable-co/ui";
import { App } from "./App";
import { ToastProvider } from "./toast";
import { LocaleProvider } from "./i18n";
import "@forkable-co/ui/ui.css";
import "./styles.css";

// Suite monitor widget: if the deployment configured it (the server injects
// window.__TYPE0_WIDGET__ from env), load type0's help + telemetry widget. No-op
// otherwise, so a standalone plan0 is unaffected.
autoMountSupportWidget();

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <LocaleProvider>
      <ToastProvider>
        <App />
      </ToastProvider>
    </LocaleProvider>
  </React.StrictMode>,
);
