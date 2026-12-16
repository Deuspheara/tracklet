/** Whether this browser shows one review queue in place of the per-team triage screens. */
import { localSwitch } from "@/lib/local-switch";

export const {
  shown: reviewShown,
  set: setReviewShown,
  useShown: useReviewShown,
} = localSwitch("tracklet.review");
