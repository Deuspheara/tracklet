/** One choice among a few, all of them in sight: radios drawn as one control. */

import { useId } from "react";

export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className="flex rounded-full border border-strong bg-control p-0.5">
      <legend className="sr-only">{label}</legend>
      {options.map((option) => (
        <label
          key={option.value}
          className="ui-button flex h-6 cursor-pointer items-center justify-center rounded-full px-3 text-xs font-medium text-fg-tertiary has-checked:bg-row-hover has-checked:text-fg has-focus-visible:outline-1 has-focus-visible:outline-brand"
        >
          <input
            type="radio"
            className="sr-only"
            name={name}
            checked={option.value === value}
            onChange={() => onChange(option.value)}
          />
          {option.label}
        </label>
      ))}
    </fieldset>
  );
}
