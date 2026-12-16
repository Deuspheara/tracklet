import { describe, expect, it } from "vitest";
import { signatureWords } from "./signed";

describe("signatureWords", () => {
  it("names the account once when its key bears the same name", () => {
    expect(
      signatureWords({ prepared_by: "key", prepared_name: "triage-bot", for_name: "triage-bot" }),
    ).toBe("Prepared with an API key, on behalf of triage-bot");
  });

  it("names both when they differ", () => {
    expect(
      signatureWords({ prepared_by: "key", prepared_name: "triage-bot", for_name: "Ada" }),
    ).toBe("Prepared by triage-bot for Ada");
  });
});
