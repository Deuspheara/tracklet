import { describe, expect, it } from "vitest";
import { segmentColors } from "./segment-colors";

describe("segmentColors", () => {
  it("colours statuses by kind, and a second of one kind apart from the first", () => {
    const colors = segmentColors([
      "status:0:Backlog",
      "status:2:In Progress",
      "status:2:In Review",
      "status:3:Done",
    ]);
    expect([...colors.values()]).toEqual([
      "bg-chart-neutral",
      "bg-chart-4",
      "bg-chart-1",
      "bg-chart-7",
    ]);
  });
  it("puts priorities on one ramp, and folds what is past eight into Other", () => {
    expect([...segmentColors(["priority:1", "priority:4", "priority:0"]).values()]).toEqual([
      "bg-ramp-1",
      "bg-ramp-4",
      "bg-chart-neutral",
    ]);
    const many = Array.from({ length: 10 }, (_, i) => `label:${i}`);
    const colors = segmentColors([...many, "label:none"]);
    expect(colors.get("label:7")).toBe("bg-chart-8");
    expect(colors.get("label:8")).toBe("bg-chart-other");
    expect(colors.get("label:none")).toBe("bg-chart-neutral");
  });
});
