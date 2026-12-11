import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Person } from "@/api/generated";
import { defaultAvatar } from "@/lib/avatar";
import { Avatar, avatarOf } from "./avatar";

const person: Person = {
  id: "00000000-0000-4000-8000-000000000000",
  name: "Ada",
  email: "ada@example.test",
  color: "#5b3fdc",
  is_agent: false,
  blocked: false,
  avatar: { character: "blob", face: "smile", color: "#5b3fdc" },
};

test("what the server sent for a person is what is drawn", () => {
  const sent = { ...person, avatar: { character: "ghost", face: "owl", color: person.color } };
  expect(avatarOf(sent)).toEqual({ character: "ghost", face: "owl" });
});

test("a value this app does not know falls back to the default", () => {
  const sent = { ...person, avatar: { character: "dragon", face: "wow", color: person.color } };
  expect(avatarOf(sent)).toEqual({
    character: defaultAvatar(person.id, false).character,
    face: "wow",
  });
});

test("someone the directory does not know is shown by their initial", () => {
  render(<Avatar name="Zed" />);
  expect(screen.getByRole("img", { name: "Zed" }).textContent).toBe("Z");
});

test("a person is drawn as a character, an agent on a rounded square", () => {
  const { container, rerender } = render(<Avatar name="Ada" user={person} size={20} />);
  expect(container.querySelector("svg path")).not.toBeNull();
  expect(screen.getByRole("img", { name: "Ada" }).style.borderRadius).toBe("50%");
  rerender(<Avatar name="Ada" user={{ ...person, is_agent: true }} size={20} />);
  expect(screen.getByRole("img", { name: "Ada (agent)" }).style.borderRadius).toBe("5.6px");
});
