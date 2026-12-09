import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { inputToDay } from "@/lib/dates";
import { DateInput } from "./date-input";

const type = (text: string) =>
  fireEvent.change(screen.getByLabelText("Due"), { target: { value: text } });

test("saves a date once its year is whole", () => {
  const onSave = vi.fn();
  render(<DateInput aria-label="Due" value={inputToDay("2026-05-14")} onSave={onSave} />);
  for (const text of ["0002-03-15", "0020-03-15", "0202-03-15"]) type(text);
  expect(onSave).not.toHaveBeenCalled();
  type("2027-03-15");
  expect(onSave.mock.calls).toEqual([[inputToDay("2027-03-15")]]);
});

test("an emptied field removes the date", () => {
  const onSave = vi.fn();
  render(<DateInput aria-label="Due" value={inputToDay("2026-05-14")} onSave={onSave} />);
  type("");
  expect(onSave.mock.calls).toEqual([[null]]);
});
