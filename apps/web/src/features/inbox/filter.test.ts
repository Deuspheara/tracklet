import { describe, expect, it } from "vitest";
import type { InboxItem } from "@/api/generated";
import { admits, picked, snoozeChoices } from "./filter";

const item = (more: Partial<InboxItem> = {}): InboxItem => ({
  id: "n",
  actor_id: "ada",
  created_at: 0,
  from_agent: false,
  kind: 0,
  read: false,
  title: "",
  priority: 1,
  project_id: "p",
  ...more,
});

describe("filtering the inbox", () => {
  const started = () => 2;

  it("asks every chosen property", () => {
    expect(admits(item(), {}, started)).toBe(true);
    expect(admits(item(), { kind: "0", priority: "1", status: "2" }, started)).toBe(true);
    expect(admits(item(), { kind: "1" }, started)).toBe(false);
    expect(admits(item({ project_id: null }), { project: "none" }, started)).toBe(true);
  });

  it("tells people from agents and one person from another", () => {
    expect(admits(item(), { from: "people" }, started)).toBe(true);
    expect(admits(item({ from_agent: true }), { from: "people" }, started)).toBe(false);
    expect(admits(item(), { from: "ada" }, started)).toBe(true);
    expect(admits(item(), { from: "alan" }, started)).toBe(false);
  });

  it("clears a value chosen twice", () => {
    expect(picked({ kind: "1" }, "kind", "1")).toEqual({});
    expect(picked({ kind: "1" }, "kind", "3")).toEqual({ kind: "3" });
  });
});

describe("snoozing until the weekend", () => {
  // December 2026: the 11th is a Friday. Local time, as the menu reads it.
  const until = (day: number, hour: number) =>
    snoozeChoices(new Date(2026, 11, day, hour).getTime()).find((c) => c.label === "This weekend")
      ?.at;
  const saturday = (day: number) => new Date(2026, 11, day, 9).getTime();

  it("is the next Saturday morning", () => {
    expect(until(7, 8)).toBe(saturday(12));
    expect(until(11, 23)).toBe(saturday(12));
  });

  it("is the following Saturday when chosen on a weekend", () => {
    expect(until(12, 8)).toBe(saturday(19));
    expect(until(13, 18)).toBe(saturday(19));
  });
});
