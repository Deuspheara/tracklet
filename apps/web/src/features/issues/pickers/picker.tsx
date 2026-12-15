/**
 * The one menu every property picker is: a searchable list in a popover, 208px wide, with the
 * digit keys choosing the first nine rows while nothing is typed.
 */

import {
  cloneElement,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
  useRef,
  useState,
} from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { PickerList } from "./picker-list";

export interface Option {
  id: string;
  label: string;
  icon?: ReactNode;
}

export interface PickerProps {
  /** What assistive technology calls the menu. */
  label: string;
  placeholder: string;
  /** A function when building them costs: it runs only while the menu is open. */
  options: Option[] | (() => Option[]);
  selected: string[];
  /** Stay open and toggle, for lists such as labels. */
  multiple?: boolean;
  onSelect: (id: string) => void;
  /** The button that opens the menu. */
  trigger: ReactElement;
  /** Set both to open the menu from outside, such as by a keyboard shortcut. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** A row made of what is typed, for menus that also take free words. */
  freeText?: (query: string) => Option | null;
}

export function Picker({
  label,
  placeholder,
  options,
  selected,
  multiple = false,
  onSelect,
  trigger,
  open: controlled,
  onOpenChange,
  freeText,
}: PickerProps) {
  const [own, setOwn] = useState(false);
  const open = controlled ?? own;
  // A list draws four of these per row, and almost none is ever opened: until the first time, a
  // picker is only its button.
  const [built, setBuilt] = useState(open);
  if (open && !built) setBuilt(true);
  const byTrigger = useRef(false);
  const popup = useRef<HTMLDivElement>(null);
  /**
   * Whether closing may return focus to the button: only if the button opened the menu (after a
   * keyboard shortcut the keys go back to the list), and only if focus has not moved on while the
   * menu was fading, or it would be pulled out of what is being typed in.
   */
  const returnFocus = () => {
    const back = byTrigger.current;
    byTrigger.current = false;
    const at = document.activeElement;
    return back && (!at || at === document.body || !!popup.current?.contains(at));
  };
  const setOpen = (next: boolean) => {
    if (next) byTrigger.current = true;
    setOwn(next);
    onOpenChange?.(next);
  };
  const choose = (id: string) => {
    onSelect(id);
    if (!multiple) setOpen(false);
  };

  if (!built) {
    const { onClick } = trigger.props as { onClick?: (event: MouseEvent) => void };
    return cloneElement(trigger, {
      "aria-haspopup": "dialog",
      "aria-expanded": false,
      onClick: (event: MouseEvent) => {
        onClick?.(event);
        setOpen(true);
      },
    } as object);
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger render={trigger} />
      {/* Clicks and keys inside the menu are not clicks and keys on the row under it. */}
      <PopoverContent
        align="start"
        ref={popup}
        finalFocus={returnFocus}
        className="w-(--size-picker-w) gap-0 p-0"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.stopPropagation()}
      >
        <PickerList
          label={label}
          placeholder={placeholder}
          options={options}
          selected={selected}
          freeText={freeText}
          onSelect={choose}
        />
      </PopoverContent>
    </Popover>
  );
}
