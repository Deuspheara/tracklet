import { expect, test, vi } from "vitest";
import { ApiError, errorMessage } from "./errors";

vi.hoisted(() => {
  Object.defineProperty(navigator, "languages", { value: ["fr-FR"], configurable: true });
});

test("a known refusal reads in French, anything else as sent", () => {
  const refused = new ApiError(
    "permission denied: only the person who created this, or an admin, can delete it",
    422,
    null,
  );
  expect(errorMessage(refused)).toBe(
    "Permission refusée : seuls la personne qui l’a créé et les administrateurs peuvent le supprimer.",
  );
  expect(errorMessage(new ApiError("title too long", 422, null))).toBe("Ce titre est trop long.");
  expect(errorMessage(ApiError.from(null))).toContain("Impossible de joindre le serveur");
  expect(errorMessage(ApiError.from(null, 502))).toBe("Une erreur s’est produite");
  expect(errorMessage(new ApiError("unknown mention", 400, null))).toBe("unknown mention");
});
