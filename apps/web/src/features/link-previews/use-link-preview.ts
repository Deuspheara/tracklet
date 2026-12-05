/**
 * The preview of one link, asked of the server once it scrolls into view and kept for the
 * session. A failure reads as "no preview": the plain link stays, and nothing is reported.
 */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { linkPreview, type Preview } from "@/api/generated";
import { useWorkspace } from "@/features/workspace/context";

export const linkPreviewKey = (ws: string, url: string) => ["linkPreview", ws, url] as const;

/** Whether the element has come near the screen; true at once where nothing can tell. */
export function useNearScreen<T extends Element>() {
  const ref = useRef<T>(null);
  const [near, setNear] = useState(typeof IntersectionObserver === "undefined");
  useEffect(() => {
    const element = ref.current;
    if (near || !element) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) setNear(true);
      },
      { rootMargin: "200px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [near]);
  return { ref, near };
}

export function useLinkPreview(url: string, enabled: boolean): Preview | null {
  const { id: ws } = useWorkspace();
  const query = useQuery({
    queryKey: linkPreviewKey(ws, url),
    queryFn: async () => {
      try {
        const { data } = await linkPreview({
          path: { ws },
          query: { url },
          throwOnError: true,
        });
        return data.preview ?? null;
      } catch {
        return null;
      }
    },
    enabled,
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 30 * 60_000,
    retry: false,
  });
  return query.data ?? null;
}
