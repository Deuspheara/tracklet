/** The six characters and their faces, drawn on a 100x100 board (style A, "Compagnons"). */
import type { ReactNode } from "react";
import type { Character, Face } from "@/lib/avatar";

const INK = "#1d1b26";

const BODIES: Record<Character, string> = {
  cat: "M18 38L20 12L38 26Q50 23 62 26L80 12L82 38Q92 52 90 70L86 100H14L10 70Q8 52 18 38Z",
  blob: "M50 20C74 20 88 40 88 66V100H12V66C12 40 26 20 50 20Z",
  peach:
    "M30 32C34 18 66 18 70 32C88 32 96 50 88 64C94 82 84 100 66 100H34C16 100 6 82 12 64C4 50 12 32 30 32Z",
  sprout:
    "M46 30C44 16 30 12 22 16C24 28 36 32 46 30C50 18 62 8 76 12C76 24 62 32 52 31C76 33 90 52 90 74V100H10V74C10 50 26 31 46 30Z",
  robot: "M22 24H78Q90 24 90 38V100H10V38Q10 24 22 24ZM46 10h8v16h-8z",
  ghost: "M54 18C82 20 94 44 88 70C84 90 80 100 80 100H16C16 100 6 82 12 56C18 30 32 16 54 18Z",
};

const stroke = { stroke: INK, strokeWidth: 6, strokeLinecap: "round" as const, fill: "none" };

const FACE_ART: Record<Face, ReactNode> = {
  wink: (
    <>
      <circle cx="36" cy="57" r="7" fill={INK} />
      <path d="M55 57H72" {...stroke} />
      <path d="M38 73Q54 84 66 69" {...stroke} />
    </>
  ),
  smile: (
    <>
      <circle cx="37" cy="56" r="7" fill={INK} />
      <circle cx="63" cy="56" r="7" fill={INK} />
      <path d="M39 72Q50 83 61 72" {...stroke} />
    </>
  ),
  happy: (
    <>
      <path d="M29 58Q37 48 45 58M55 58Q63 48 71 58" {...stroke} />
      <path d="M40 70H60Q58 84 50 84T40 70Z" fill={INK} />
    </>
  ),
  owl: (
    <>
      <circle cx="36" cy="56" r="12" fill="#fff" />
      <circle cx="64" cy="56" r="12" fill="#fff" />
      <circle cx="38" cy="58" r="6" fill={INK} />
      <circle cx="62" cy="58" r="6" fill={INK} />
      <path d="M43 78H57" {...stroke} />
    </>
  ),
  visor: (
    <>
      <rect x="24" y="46" width="52" height="22" rx="11" fill={INK} />
      <circle cx="39" cy="57" r="5" fill="#fff" />
      <circle cx="61" cy="57" r="5" fill="#fff" />
      <path d="M42 80H58" {...stroke} />
    </>
  ),
  wow: (
    <>
      <circle cx="35" cy="55" r="7" fill={INK} />
      <circle cx="65" cy="55" r="7" fill={INK} />
      <ellipse cx="50" cy="75" rx="8" ry="10" fill={INK} />
    </>
  ),
};

/** One character with one face, in the colour of its body, as the inside of an `<svg>`. */
export function Companion({
  character,
  face,
  body,
}: {
  character: Character;
  face: Face;
  body: string;
}) {
  return (
    <>
      <path d={BODIES[character]} fill={body} />
      {FACE_ART[face]}
    </>
  );
}
