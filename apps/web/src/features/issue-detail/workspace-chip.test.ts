import { describe, expect, it } from "vitest";
import cases from "../../../../../crates/model/tests/workspace_chip_cases.json";
import { chipColor, workspaceChip } from "./git-state";

describe("workspaceChip", () => {
  for (const c of cases.cases) {
    it(`reads as the server does: ${c.name}`, () => {
      expect(workspaceChip(c.workspace, c.links)).toEqual({
        chip: c.chip,
        label: c.label,
        link: c.link,
      });
    });
  }

  it("colours an open request, a merge and a close like the links", () => {
    expect(chipColor("pr_open")).toBe("text-ok");
    expect(chipColor("mr_open")).toBe("text-ok");
    expect(chipColor("merged")).toBe("text-brand");
    expect(chipColor("closed")).toBe("text-danger");
    expect(chipColor("committed")).toBe("text-fg-tertiary");
  });
});
