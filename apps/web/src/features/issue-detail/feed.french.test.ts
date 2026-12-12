import { expect, test, vi } from "vitest";
import type { Activity } from "@/api/generated";
import { describeChange } from "./feed";

// The language is fixed when the words are first loaded, so set it before the imports.
vi.hoisted(() => {
  Object.defineProperty(navigator, "languages", { get: () => ["fr-FR"] });
});

const priority = (from: string | null, to: string): Activity => ({
  id: "priority",
  field: "priority",
  from,
  to,
  actor_id: "u",
  actor_name: "Ada",
  created_at: 25,
});

test("priorities the server names in English read in French", () => {
  expect(describeChange(priority("No priority", "Urgent"))).toBe(
    "a changé la priorité de Aucune priorité à Urgente",
  );
  expect(describeChange(priority("Low", "Medium"))).toBe("a changé la priorité de Basse à Moyenne");
  expect(describeChange(priority(null, "High"))).toBe("a défini la priorité : Élevée");
  // A value we do not know is shown as sent.
  expect(describeChange(priority(null, "7"))).toBe("a défini la priorité : 7");
});
