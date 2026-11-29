import "@/lib/zod-setup";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { configureApi } from "@/api/client";
import { App } from "@/app/app";
import { parseEmailLink, takeEmailLink } from "@/features/auth/email-link";
import { startTheme } from "@/features/theme/theme";
import { fullPath } from "@/lib/paths";
import "@/styles/index.css";

const link = parseEmailLink(window.location.hash);
if (link) window.history.replaceState(null, "", fullPath(`/${takeEmailLink(link)}`));

configureApi();
startTheme();

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
