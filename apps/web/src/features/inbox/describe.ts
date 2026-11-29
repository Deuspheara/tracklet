/** What a notification says under its title. Pure. */

/** By `InboxItem.kind`. */
const SAID: Record<number, (who: string) => string> = {
  0: (who) => `${who} assigned you`,
  1: (who) => `${who} mentioned you`,
  2: (who) => `Status changed by ${who}`,
  3: (who) => `${who} commented`,
  4: () => "You asked to be reminded about this issue",
  6: (who) => `${who} reacted`,
  7: (who) => `${who} changed this document`,
};

export const describeNotification = (kind: number, who: string) =>
  SAID[kind]?.(who) ?? `${who} updated this`;
