/**
 * Every screen passes the automatic accessibility checks in both themes, can be walked with the
 * Tab key, and fits a phone. Pull requests check the dark theme; the rest runs every night
 * (`@nightly`, see playwright.config.ts).
 */
import AxeBuilder from "@axe-core/playwright";
import { expect } from "@playwright/test";
import { everyScreen, open } from "./every-screen";
import { signIn, test } from "./support";

// Each theme's screens in two halves: CI runs the halves side by side (they only read).
for (const theme of ["dark", "light"] as const) {
  for (const half of [0, 1]) {
    const tag = theme === "dark" ? [] : ["@nightly"];
    test(`accessibility in ${theme}, half ${half + 1}`, { tag }, async ({ page }) => {
      test.setTimeout(240_000);
      await page.addInitScript((t) => localStorage.setItem("tracklet.theme", t), theme);
      await signIn(page);
      const problems: string[] = [];
      const screens = await everyScreen(page);
      const middle = Math.ceil(screens.length / 2);
      for (const screen of half === 0 ? screens.slice(0, middle) : screens.slice(middle)) {
        await open(page, screen);
        const result = await new AxeBuilder({ page })
          .withTags(["wcag2a", "wcag2aa", "wcag21aa", "best-practice"])
          .analyze();
        for (const found of result.violations) {
          problems.push(`${screen}: ${found.id} ${found.nodes[0]?.html.slice(0, 160)}`);
        }
      }
      expect(problems).toEqual([]);
    });
  }
}

/** As many presses of Tab as it takes to see whether focus is stuck or lost. */
const PRESSES = 60;

test("every screen can be walked with the Tab key", { tag: "@nightly" }, async ({ page }) => {
  test.setTimeout(240_000);
  await signIn(page);
  const problems: string[] = [];
  for (const screen of await everyScreen(page)) {
    await open(page, screen);
    let stuck = 0;
    let last = "";
    for (let press = 0; press < PRESSES; press++) {
      await page.keyboard.press("Tab");
      const at = await page.evaluate(() => {
        const el = document.activeElement as HTMLElement | null;
        if (!el || el === document.body) return null;
        el.scrollIntoView({ block: "nearest", inline: "nearest" });
        const box = el.getBoundingClientRect();
        const style = getComputedStyle(el);
        // Seen: it takes room, in the window, and nothing above it is see-through.
        let hidden = style.visibility === "hidden" || box.width === 0 || box.height === 0;
        hidden ||= box.right <= 0 || box.left >= innerWidth || box.bottom <= 0;
        for (let up: Element | null = el; up; up = up.parentElement) {
          hidden ||= getComputedStyle(up).opacity === "0";
        }
        const mark = `${el.tagName} ${el.getAttribute("aria-label") ?? el.textContent?.slice(0, 40)}`;
        return { key: `${mark} ${box.x},${box.y}`, mark: el.outerHTML.slice(0, 160), hidden };
      });
      if (!at) continue;
      if (at.hidden) problems.push(`${screen}: focus on something unseen: ${at.mark}`);
      stuck = at.key === last ? stuck + 1 : 0;
      last = at.key;
      // A date field has a few stops of its own. A text editor keeps Tab for indenting, and
      // says so by leaving with Escape.
      if (stuck === 6) {
        await page.keyboard.press("Escape");
        await page.keyboard.press("Tab");
        const still = await page.evaluate(
          () => document.activeElement?.outerHTML.slice(0, 160) ?? "",
        );
        if (still === at.mark) {
          problems.push(`${screen}: Tab does not leave ${at.mark}`);
          break;
        }
      }
    }
  }
  expect([...new Set(problems)]).toEqual([]);
});

test("every screen fits a phone", { tag: "@nightly" }, async ({ page }) => {
  test.setTimeout(240_000);
  await signIn(page);
  const screens = await everyScreen(page);
  await page.setViewportSize({ width: 390, height: 844 });
  const problems: string[] = [];
  for (const screen of screens) {
    await open(page, screen);
    // What reaches past the window must be somewhere it can be scrolled to.
    const lost = await page.evaluate(() => {
      const scrolls = (el: Element) => /auto|scroll/.test(getComputedStyle(el).overflowX);
      const found: string[] = [];
      for (const el of document.querySelectorAll("main *, header *")) {
        const box = el.getBoundingClientRect();
        if (box.width === 0 || box.height === 0 || box.right <= innerWidth + 1) continue;
        // Only the outermost of what sticks out is named.
        const parent = el.parentElement?.getBoundingClientRect();
        if (parent && parent.right > innerWidth + 1) continue;
        let reachable = false;
        let shortened = false;
        for (let up = el.parentElement; up; up = up.parentElement) {
          reachable ||= scrolls(up) && up.scrollWidth > up.clientWidth;
          // Words cut with an ellipsis are cut on purpose.
          shortened ||= getComputedStyle(up).textOverflow === "ellipsis";
        }
        if (!reachable && !shortened) {
          found.push(`${Math.round(box.right)}px ${el.outerHTML.slice(0, 140)}`);
        }
      }
      const page = document.documentElement;
      if (page.scrollWidth > page.clientWidth) found.push(`the page is ${page.scrollWidth}px wide`);
      return found.slice(0, 4);
    });
    problems.push(...lost.map((what) => `${screen}: ${what}`));
  }
  expect(problems).toEqual([]);
});
