import { expect, test } from "vitest";
import { pickLanguage, translate } from ".";

test("the reader's first known language wins, English otherwise", () => {
  expect(pickLanguage(["de-DE", "fr-CA", "en-US"])).toBe("fr");
  expect(pickLanguage(["de-DE"])).toBe("en");
  expect(pickLanguage([])).toBe("en");
});

test("placeholders are filled in", () => {
  expect(translate("fr", "auth.link.confirm", { email: "ada@acme.test" })).toBe(
    "Se connecter en tant que ada@acme.test ?",
  );
});
