/** An address made from a name. Pages of the app have their own words, which it avoids. */
const TAKEN = new Set(["sign-in", "link", "invite", "open", "new-workspace", "api", "assets"]);

export function slugOf(name: string): string {
  const slug = name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
  return TAKEN.has(slug) ? `${slug}-team` : slug;
}
