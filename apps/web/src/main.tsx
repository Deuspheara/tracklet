import "@/lib/zod-setup";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { configureApi } from "@/api/client";
import { App } from "@/app/app";
import { parseEmailLink, takeEmailLink } from "@/features/auth/email-link";
import { startErrorReporting } from "@/features/error-reporting/report";
import { startForm } from "@/features/shell/use-form";
import { startTheme } from "@/features/theme/theme";
import { language } from "@/i18n";
import { fullPath } from "@/lib/paths";
import "@/styles/index.css";

const link = parseEmailLink(window.location.hash);
if (link) window.history.replaceState(null, "", fullPath(`/${takeEmailLink(link)}`));

document.documentElement.lang = language;
configureApi();
// After the sign-in link is taken out of the address; it never waits for the first screen.
void startErrorReporting();
startTheme();
startForm();

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
