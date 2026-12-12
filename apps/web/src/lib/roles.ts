/** Workspace roles by their stored value. */
export const ROLES = ["Guest", "Member", "Admin", "Owner"] as const;
export const ADMIN = 2;
export const OWNER = 3;

/**
 * Whether Delete is worth offering: admins remove anything, others only what they created. The
 * server decides; this only hides a button it would refuse.
 */
export const mayDelete = (me: { role: number; user_id: string }, creatorId: string | undefined) =>
  me.role >= ADMIN || creatorId === me.user_id;

/** Someone removed from the workspace keeps their name on past work, and is offered nowhere. */
export const isMember = (user: { role?: number | null }) => user.role != null;
