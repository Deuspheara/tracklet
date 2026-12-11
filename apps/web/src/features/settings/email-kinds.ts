import { t } from "@/i18n";

/** Which notifications can arrive by email: bit `kind` of `EmailPrefs.kinds`. */
export const EMAIL_KINDS = [
  {
    kind: 0,
    title: t("admin.kinds.assignments"),
    description: t("admin.kinds.assignments.description"),
  },
  { kind: 1, title: t("admin.kinds.mentions"), description: t("admin.kinds.mentions.description") },
  { kind: 2, title: t("admin.kinds.status"), description: t("admin.kinds.status.description") },
  { kind: 3, title: t("admin.kinds.comments"), description: t("admin.kinds.comments.description") },
  {
    kind: 4,
    title: t("admin.kinds.reminders"),
    description: t("admin.kinds.reminders.description"),
  },
  {
    kind: 6,
    title: t("admin.kinds.reactions"),
    description: t("admin.kinds.reactions.description"),
  },
  {
    kind: 7,
    title: t("admin.kinds.documents"),
    description: t("admin.kinds.documents.description"),
  },
] as const;

/** Assignments, mentions and reminders, the server's own default. */
export const DEFAULT_KINDS = 1 | (1 << 1) | (1 << 4);

export const hasKind = (kinds: number, kind: number) => (kinds & (1 << kind)) !== 0;
export const toggleKind = (kinds: number, kind: number) => kinds ^ (1 << kind);
