import { expect, test, vi } from "vitest";
import type { Directory } from "@/api/generated";
import { DELETED_NAME, withReadableNames } from "./lookups";

vi.hoisted(() => {
  Object.defineProperty(navigator, "languages", { value: ["fr-FR"], configurable: true });
});

const directory = {
  users: [
    { id: "a", name: DELETED_NAME },
    { id: "b", name: "Ana" },
  ],
} as unknown as Directory;

test("an erased person's name reads in French, other names stay", () => {
  const { users } = withReadableNames(directory);
  expect(users[0]?.name).toBe("Utilisateur supprimé");
  expect(users[1]?.name).toBe("Ana");
});
