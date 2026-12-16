import { useState } from "react";

/**
 * The last value that was there. A dialog fades out after its state is cleared, and it keeps
 * drawing this while it does, instead of emptying first.
 */
export function useLast<T>(value: T | null): T | null {
  const [last, setLast] = useState(value);
  if (value !== null && value !== last) setLast(value);
  return value ?? last;
}
