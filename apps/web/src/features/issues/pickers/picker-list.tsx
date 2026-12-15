/**
 * The searchable list of a picker, with the digit keys choosing the first nine rows while
 * nothing is typed. In a popover beside a button (`picker`) or in a dialog.
 */

import { Command as CommandPrimitive } from "cmdk";
import { useState } from "react";
import { Command, CommandEmpty, CommandItem, CommandList } from "@/components/ui/command";
import { t } from "@/i18n";
import type { PickerProps } from "./picker";

export function PickerList({
  label,
  placeholder,
  options: given,
  selected,
  freeText,
  onSelect,
}: Pick<PickerProps, "label" | "placeholder" | "options" | "selected" | "freeText" | "onSelect">) {
  const [query, setQuery] = useState("");
  const options = typeof given === "function" ? given() : given;
  const typed = freeText?.(query);
  const rows = typed && !options.some((o) => o.id === typed.id) ? [typed, ...options] : options;
  // A menu that moves on to another list starts its search afresh.
  const [listed, setListed] = useState(label);
  if (listed !== label) {
    setListed(label);
    setQuery("");
  }
  return (
    <Command label={label} defaultValue={selected[0]} className="p-0">
      <CommandPrimitive.Input
        autoFocus
        value={query}
        onValueChange={setQuery}
        placeholder={placeholder}
        className="h-9 w-full border-b border-subtle bg-transparent px-3 outline-none placeholder:text-fg-quaternary"
        onKeyDown={(e) => {
          const digit = query === "" ? rows[Number(e.key) - 1] : undefined;
          if (digit && /^[1-9]$/.test(e.key)) {
            e.preventDefault();
            onSelect(digit.id);
          }
        }}
      />
      {/* Choosing with the mouse leaves the cursor in the search box, ready for more. */}
      <CommandList className="p-1" onMouseDown={(e) => e.preventDefault()}>
        <CommandEmpty className="py-3 text-fg-tertiary">{t("pick.nothing")}</CommandEmpty>
        {rows.map((option, i) => (
          <CommandItem
            key={option.id}
            value={option.id}
            // A row made from the typing always matches it.
            keywords={option === typed ? [query] : [option.label]}
            data-checked={selected.includes(option.id)}
            onSelect={() => onSelect(option.id)}
            className="h-(--size-picker-row-h) py-0"
          >
            {option.icon}
            <span className="min-w-0 flex-1 truncate">{option.label}</span>
            {i < 9 && <span className="order-last text-xs text-fg-tertiary">{i + 1}</span>}
          </CommandItem>
        ))}
      </CommandList>
    </Command>
  );
}
