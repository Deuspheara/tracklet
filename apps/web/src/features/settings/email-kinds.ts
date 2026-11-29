/** Which notifications can arrive by email: bit `kind` of `EmailPrefs.kinds`. */
export const EMAIL_KINDS = [
  { kind: 0, title: "Assignments", description: "An issue is assigned to you." },
  { kind: 1, title: "Mentions", description: "Someone writes @you." },
  { kind: 2, title: "Status changes", description: "An issue you follow moves." },
  { kind: 3, title: "Comments", description: "Someone comments on an issue you follow." },
  { kind: 4, title: "Reminders", description: "A reminder you asked for." },
  { kind: 6, title: "Reactions", description: "Someone reacts to what you wrote." },
  { kind: 7, title: "Documents", description: "A document you follow changes." },
] as const;

/** Assignments, mentions and reminders, the server's own default. */
export const DEFAULT_KINDS = 1 | (1 << 1) | (1 << 4);

export const hasKind = (kinds: number, kind: number) => (kinds & (1 << kind)) !== 0;
export const toggleKind = (kinds: number, kind: number) => kinds ^ (1 << kind);
