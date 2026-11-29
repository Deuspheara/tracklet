import { expect, test } from "vitest";
import { slugOf } from "./slug";

test("an address comes from the name", () => {
  expect(slugOf("Pixel Vortex!")).toBe("pixel-vortex");
  expect(slugOf("Éléphant & Co")).toBe("elephant-co");
  expect(slugOf("Invite")).toBe("invite-team");
});
