import { useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { COLORS } from "@/lib/palette";
import { Dot } from "./pill";

export function ColorPicker({
  value,
  onChange,
  label,
}: {
  value: string;
  onChange: (color: string) => void;
  label: string;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        aria-label={label}
        className="flex size-7 shrink-0 items-center justify-center rounded-full hover:bg-popover-hover"
      >
        <Dot color={value} size={12} />
      </PopoverTrigger>
      <PopoverContent align="start" className="w-auto flex-row gap-1 p-2">
        {COLORS.map((color) => (
          <button
            key={color}
            type="button"
            aria-label={color}
            aria-pressed={color === value}
            onClick={() => {
              onChange(color);
              setOpen(false);
            }}
            className="flex size-6 items-center justify-center rounded-full hover:bg-popover-hover aria-pressed:ring-1 aria-pressed:ring-brand"
          >
            <Dot color={color} size={14} />
          </button>
        ))}
      </PopoverContent>
    </Popover>
  );
}
