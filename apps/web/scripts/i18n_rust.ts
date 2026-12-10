/**
 * The Rust form of the translations: one constant per key holding the text in every language,
 * English first, so that a key that does not exist fails the build. Plural messages are left out
 * until the Mac app says one.
 */
type Message = string | Record<string, string>;

const constant = (key: string) =>
  key
    .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
    .replace(/[^A-Za-z0-9]+/g, "_")
    .toUpperCase();

/** A Rust string literal: only the backslash, the quote and the line break need escaping. */
const literal = (text: string) =>
  `"${text.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n")}"`;

export function rustMessages(languages: string[], tables: Map<string, Message>[]): string {
  const constants = [...tables[0]!.keys()].flatMap((key) => {
    const texts = tables.map((table) => table.get(key));
    if (!texts.every((text) => typeof text === "string")) return [];
    return [`pub const ${constant(key)}: Msg = Msg(&[${texts.map(literal).join(", ")}]);`];
  });
  return `//! Written by apps/web/scripts/i18n.ts from i18n/. Do not edit.
#![allow(dead_code)] // Words the web app also says have no reader here.
use super::Msg;

pub const LANGUAGES: &[&str] = &[${languages.map(literal).join(", ")}];
${constants.join("\n")}
`;
}
