/** The address a person opens to accept an invitation (the server mails the same page). */
export const inviteLink = (token: string, origin = window.location.origin) =>
  `${origin}/invite#${token}`;
