import { describe, expect, it } from "vitest";
import { directory } from "@/test/fixtures";
import { assigneeOptions, delegateOptions } from "./options";

describe("people offered to take an issue", () => {
  const [ada] = directory.users;
  if (!ada) throw new Error("the fixture has a user");
  const users = [
    ada,
    { ...ada, id: "gone", name: "Gone", role: null },
    { ...ada, id: "bot", name: "Bot", is_agent: true, role: 1 },
    { ...ada, id: "old-bot", name: "Old bot", is_agent: true, role: null },
  ];
  const names = (options: { label: string }[]) => options.slice(1).map((o) => o.label);

  it("leaves out whoever was removed from the workspace", () => {
    expect(names(assigneeOptions({ ...directory, users }))).toEqual(["Ada"]);
    expect(names(delegateOptions({ ...directory, users }))).toEqual(["Bot"]);
  });
});
