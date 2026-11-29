/** The git branch of an issue, named as the desktop names it by default. Pure. */

/** Lowercase ASCII: runs of other characters become one `-`, at most 48 characters. */
export const slugify = (text: string) =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48)
    .replace(/-+$/, "");

/** `ada/eng-12-fix-login-bug` */
export const branchName = (user: string, identifier: string, title: string) =>
  `${slugify(user)}/${identifier.toLowerCase()}-${slugify(title)}`;
