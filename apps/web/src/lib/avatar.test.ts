import { expect, test } from "vitest";
import {
  avatarTones,
  CHARACTERS,
  defaultAvatar,
  defaultProjectIcon,
  FACES,
  hueOf,
  PROJECT_ICONS,
  SWATCHES,
} from "./avatar";

// The last 4 bytes of the id are the number n: 0x0000002a = 42.
const id = "11111111-2222-4333-8444-55550000002a";

test("a default is drawn from the last 4 bytes of the id, as on the server", () => {
  expect(defaultAvatar(id)).toEqual({
    character: CHARACTERS[42 % 6],
    face: FACES[Math.floor(42 / 6) % 6],
  });
  expect(defaultProjectIcon(id)).toBe(PROJECT_ICONS[42 % 12]);
  expect(defaultAvatar("00000000-0000-4000-8000-0000ffffffff").character).toBe(
    CHARACTERS[4294967295 % 6],
  );
});

test("two UUIDv7 made together do not look alike", () => {
  const a = "01a261bf-b463-7644-acd1-85a800000000";
  const b = "01a261bf-b463-7a10-9f02-11c30000000d";
  expect(defaultAvatar(a)).not.toEqual(defaultAvatar(b));
  expect(defaultProjectIcon(a)).not.toBe(defaultProjectIcon(b));
});

test("agents are always robots, their face drawn the same way", () => {
  expect(defaultAvatar(id, true)).toEqual({ character: "robot", face: defaultAvatar(id).face });
});

test("the colour of a tile comes from the hue of the chosen colour", () => {
  expect(hueOf("#ff0000").hue).toBe(0);
  expect(hueOf("#00ff00").hue).toBe(120);
  expect(hueOf("#0000ff").hue).toBe(240);
  expect(avatarTones("#0000ff")).toEqual({ tile: "hsl(240 80% 88%)", body: "hsl(240 72% 62%)" });
  // A grey keeps no hue to speak of.
  expect(hueOf("#95a2b3").grey).toBe(false);
  expect(hueOf("#808080").grey).toBe(true);
  expect(hueOf("not a colour").hue).toBe(245);
});

test("there are nine swatches, each a hex colour", () => {
  expect(SWATCHES).toHaveLength(9);
  for (const color of SWATCHES) expect(color).toMatch(/^#[0-9a-f]{6}$/);
});
