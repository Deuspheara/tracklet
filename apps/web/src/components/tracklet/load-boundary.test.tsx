import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import { LoadBoundary } from "./load-boundary";

test("a part that fails to load shows a retry and leaves the rest alone", async () => {
  let broken = true;
  const Part = () => {
    if (broken) throw new Error("chunk");
    return <p>loaded</p>;
  };
  const retry = vi.fn(() => {
    broken = false;
  });
  vi.spyOn(console, "error").mockImplementation(() => {});
  render(
    <>
      <p>rest</p>
      <LoadBoundary onRetry={retry}>
        <Part />
      </LoadBoundary>
    </>,
  );
  expect(screen.getByText("rest")).toBeVisible();
  await userEvent.click(await screen.findByRole("button"));
  expect(retry).toHaveBeenCalled();
  expect(await screen.findByText("loaded")).toBeVisible();
});
