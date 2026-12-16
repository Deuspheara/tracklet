import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { SessionRecap } from "./session-recap";
import { signatureWords } from "./signed";

describe("signatureWords", () => {
  const signed = { prepared_by: "assistant" as const, for_name: "Ada" };

  it("says who prepared and who validated, and how", () => {
    expect(signatureWords({ ...signed, how: "approved", validated_by: "Grace" })).toBe(
      "Prepared by the assistant for Ada, approved by Grace",
    );
    expect(signatureWords({ ...signed, how: "approved_edited", validated_by: "Ada" })).toMatch(
      /edited and approved by Ada$/,
    );
    expect(signatureWords({ ...signed, how: "automatic" })).toMatch(/applied automatically$/);
  });

  it("says no more than was recorded", () => {
    expect(signatureWords(null)).toBeNull();
    expect(signatureWords({ prepared_by: "key", prepared_name: "CI", for_name: "Ada" })).toBe(
      "Prepared by CI for Ada",
    );
    expect(signatureWords({ prepared_by: "app", how: "batch" })).toBe(
      "Prepared by a connected app for a former member, approved by a former member in a batch",
    );
  });
});

describe("SessionRecap", () => {
  const call = { call_id: "c1", tool: "move_state", summary: "Move ENG-1 to Done." };

  it("gives three lines that open on their lists", async () => {
    render(
      <SessionRecap
        recap={{
          done: [call],
          not_done: [{ ...call, call_id: "c2", summary: "Delete ENG-2.", status: "rejected" }],
          reported: null,
        }}
      />,
    );
    expect(screen.getByText("Flagged by the agent: nothing reported")).toBeVisible();
    expect(screen.getByText(call.summary)).not.toBeVisible();
    await userEvent.click(screen.getByText("Changes made: 1"));
    expect(screen.getByText(call.summary)).toBeVisible();
    await userEvent.click(screen.getByText("Not done: 1"));
    expect(screen.getByText(/^Delete ENG-2\. · /)).toBeVisible();
  });

  it("shows the agent's own word", () => {
    render(
      <SessionRecap
        recap={{ done: [], not_done: [], reported: { not_done: [], unsure: ["The date"] } }}
      />,
    );
    expect(screen.getByText("Flagged by the agent: 1")).toBeVisible();
    expect(screen.getByText("To check: The date")).toBeInTheDocument();
  });

  it("is absent when there is nothing to say", () => {
    const { container } = render(
      <SessionRecap recap={{ done: [], not_done: [], reported: null }} />,
    );
    expect(container).toBeEmptyDOMElement();
  });
});
