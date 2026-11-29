import { renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { IssueSummary } from "@/api/generated";
import { currentSubject, useIssueSubject } from "./subject";

const issue = (id: string) => ({ id }) as IssueSummary;
const list = (...ids: string[]) => ({ issues: ids.map(issue), place: "list" as const });

describe("the subject of commands", () => {
  it("is what the latest screen with issues shows, and goes with it", () => {
    const first = renderHook(({ ids }) => useIssueSubject(list(...ids)), {
      initialProps: { ids: ["a"] },
    });
    const second = renderHook(({ ids }) => useIssueSubject(list(...ids)), {
      initialProps: { ids: [] as string[] },
    });
    expect(currentSubject()?.issues[0]?.id).toBe("a");
    second.rerender({ ids: ["b"] });
    expect(currentSubject()?.issues[0]?.id).toBe("b");
    // A change on the first screen does not move it to the front.
    first.rerender({ ids: ["c"] });
    expect(currentSubject()?.issues[0]?.id).toBe("b");
    second.unmount();
    expect(currentSubject()?.issues[0]?.id).toBe("c");
    first.unmount();
    expect(currentSubject()).toBeNull();
  });
});
