/**
 * The reporter itself, loaded only when the server gives a DSN (`report.ts`).
 *
 * Only what reports errors is on: uncaught errors and rejections, errors in timers and event
 * handlers, causes. No breadcrumbs, sessions, tracing, replay, request data or user: the SDK's
 * defaults are off and nothing else is added. Reports go to this server (`/api/web/errors`),
 * which passes them on, and each one is rebuilt by `filter.ts` before it leaves.
 */
import {
  browserApiErrorsIntegration,
  captureException,
  dedupeIntegration,
  globalHandlersIntegration,
  init,
  linkedErrorsIntegration,
} from "@sentry/react";
import { APP_HEADER } from "@/api/client";
import { fullPath } from "@/lib/paths";
import { judge, Throttle } from "./filter";
import { currentPattern } from "./report";

export function start(settings: { dsn: string; environment: string }) {
  const throttle = new Throttle();
  init({
    dsn: settings.dsn,
    environment: settings.environment,
    release: import.meta.env.TRACKLET_RELEASE,
    tunnel: "/api/web/errors",
    transportOptions: { headers: { [APP_HEADER]: "1" } },
    defaultIntegrations: false,
    integrations: [
      globalHandlersIntegration(),
      browserApiErrorsIntegration(),
      linkedErrorsIntegration(),
      dedupeIntegration(),
    ],
    // Nothing about people or requests, whatever an integration would add.
    dataCollection: {
      userInfo: false,
      cookies: false,
      httpHeaders: false,
      httpBodies: [],
      urlQueryParams: false,
      graphQL: { document: false, variables: false },
      genAI: { inputs: false, outputs: false },
      mcp: { inputs: false, outputs: false },
      databaseQueryData: false,
      queues: false,
      stackFrameVariables: false,
      frameContextLines: 0,
    },
    // The app's own fetch errors keep their messages.
    enhanceFetchErrorMessages: false,
    maxBreadcrumbs: 0,
    beforeBreadcrumb: () => null,
    sendClientReports: false,
    beforeSend: (event, hint) =>
      judge(event, hint.originalException, {
        place: () => ({
          origin: window.location.origin,
          pattern: fullPath(currentPattern()),
          userAgent: navigator.userAgent,
        }),
        random: Math.random,
        now: Date.now,
        throttle,
      }),
  });
  return (error: unknown, handled: boolean) => {
    captureException(error, {
      mechanism: { type: handled ? "tracklet.caught" : "tracklet.screen", handled },
    });
  };
}
