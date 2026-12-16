/** Whether this browser shows the journal in place of the old activity list. */
import { localSwitch } from "@/lib/local-switch";

export const {
  shown: journalShown,
  set: setJournalShown,
  useShown: useJournalShown,
} = localSwitch("tracklet.journal");
