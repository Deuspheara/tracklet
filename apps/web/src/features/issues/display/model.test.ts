import { describe, expect, it } from "vitest";
import { defaultDisplay, parseDisplay, partsOf, serverDisplay } from "./model";

describe("display options", () => {
  it("read the desktop's stored form, keeping what is known", () => {
    const read = parseDisplay('{"grouping":"Priority","ordering":"Sideways","board":true}');
    expect(read).toMatchObject({ grouping: "Priority", ordering: "Priority", board: true });
    expect(read?.props.id).toBe(true);
    expect(parseDisplay("no")).toBeNull();
  });

  it("send the server what changes the list", () => {
    expect(JSON.parse(serverDisplay(defaultDisplay()))).not.toHaveProperty("props");
    expect(partsOf({ ...defaultDisplay(), sub_grouping: "Status" })).toBe("None");
  });
});
