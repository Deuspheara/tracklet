import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import { ids } from "@/test/fixtures";
import { InWorkspace, testClient } from "@/test/render";
import { StatusPicker } from "./property-pickers";

test("the digit keys choose a status, and the current one is ticked", async () => {
  const onChange = vi.fn();
  const user = userEvent.setup();
  render(
    <InWorkspace client={testClient()}>
      <StatusPicker
        teamId={ids.team}
        value={ids.todo}
        onChange={onChange}
        trigger={<button type="button">Status</button>}
      />
    </InWorkspace>,
  );
  await user.click(screen.getByRole("button", { name: "Status" }));
  expect(await screen.findByRole("option", { name: /Todo/ })).toHaveAttribute(
    "data-checked",
    "true",
  );
  await user.keyboard("2");
  expect(onChange).toHaveBeenCalledWith(ids.progress);
});
