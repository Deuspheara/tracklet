import { useEffect } from "react";

const APP = "Tracklet";

/** Names the browser tab after what is shown; nothing leaves the app's own name. */
export function useTitle(name: string | undefined) {
  useEffect(() => {
    if (!name) return;
    document.title = `${name} · ${APP}`;
    return () => {
      document.title = APP;
    };
  }, [name]);
}
