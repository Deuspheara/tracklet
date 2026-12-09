import { expect, test } from "vitest";
import { bindOf, shortcut } from "./keymap";

test("the desktop's keys, as tinykeys and the keycaps write them", () => {
  expect(shortcut("list", "tracklet::GoInbox")).toEqual({ bind: ["g i"], keys: ["G", "I"] });
  expect(bindOf("global", "tracklet::OpenPalette")).toBe("$mod+k");
  expect(bindOf("global", "tracklet::CopyGitBranch")).toBe("$mod+Shift+Period");
  expect(shortcut("rows", "tracklet::SelectNext").bind).toEqual(["j", "ArrowDown"]);
  expect(shortcut("app", "tracklet::Redo").bind).toEqual(["$mod+Shift+KeyZ", "Control+KeyY"]);
  expect(shortcut("app", "tracklet::OpenHelp").bind).toEqual(["?", "Shift+?"]);
});
