import { describe, expect, it } from "vitest";
import { type Connection, standing, summary } from "./github-app-status";

const now = 1_000_000_000;
const connection: Connection = {
  id: "c1",
  account: "acme",
  created_at: now,
  revoked: false,
  health: "healthy",
  synced_at: now - 3_600_000,
  next_sync_at: now + 2 * 3_600_000,
  changed_at: null,
  problem: null,
  repositories: ["acme/app"],
  skipped: [],
};

describe("standing", () => {
  it("says the worst thing first", () => {
    expect(standing(connection)).toEqual({ label: "Receiving deliveries", tone: "good" });
    expect(standing({ ...connection, health: "unproven" }).tone).toBe("quiet");
    expect(standing({ ...connection, health: "failing" }).label).toBe("Deliveries missed");
    expect(standing({ ...connection, problem: "x" }).label).toBe("Sync failing");
    expect(standing({ ...connection, problem: "x", revoked: true }).label).toBe("Access removed");
  });
});

describe("summary", () => {
  it("counts repositories and says when", () => {
    expect(summary(connection, now)).toBe("1 repository · read 1h ago · next in 2h");
    expect(summary({ ...connection, repositories: ["a/b", "a/c"], next_sync_at: null }, now)).toBe(
      "2 repositories · read 1h ago",
    );
    expect(summary({ ...connection, synced_at: null }, now)).toBe("Not read yet.");
    expect(summary({ ...connection, revoked: true }, now)).toMatch(/Connect again/);
  });
});
