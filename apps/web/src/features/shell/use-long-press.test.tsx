import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useLongPress } from "./use-long-press";

function Row({ onPress, onOpen }: { onPress: () => void; onOpen: () => void }) {
  const press = useLongPress(onPress);
  return (
    <button type="button" {...press.handlers} onClick={() => press.swallowClick() || onOpen()}>
      row
    </button>
  );
}

describe("useLongPress", () => {
  afterEach(() => vi.useRealTimers());

  it("calls the press after a held finger, and the click that follows does nothing", () => {
    vi.useFakeTimers();
    const onPress = vi.fn();
    const onOpen = vi.fn();
    render(<Row onPress={onPress} onOpen={onOpen} />);
    const row = screen.getByRole("button");
    fireEvent.pointerDown(row, { pointerType: "touch", clientX: 10, clientY: 10 });
    vi.advanceTimersByTime(500);
    fireEvent.pointerUp(row);
    fireEvent.click(row);
    expect(onPress).toHaveBeenCalledOnce();
    expect(onOpen).not.toHaveBeenCalled();
  });

  it("leaves a tap, a scroll and the mouse alone", () => {
    vi.useFakeTimers();
    const onPress = vi.fn();
    const onOpen = vi.fn();
    render(<Row onPress={onPress} onOpen={onOpen} />);
    const row = screen.getByRole("button");
    // A tap.
    fireEvent.pointerDown(row, { pointerType: "touch", clientX: 10, clientY: 10 });
    vi.advanceTimersByTime(200);
    fireEvent.pointerUp(row);
    fireEvent.click(row);
    // A scroll.
    fireEvent.pointerDown(row, { pointerType: "touch", clientX: 10, clientY: 10 });
    fireEvent.pointerMove(row, { pointerType: "touch", clientX: 10, clientY: 40 });
    vi.advanceTimersByTime(600);
    // A mouse held down.
    fireEvent.pointerDown(row, { pointerType: "mouse" });
    vi.advanceTimersByTime(600);
    expect(onPress).not.toHaveBeenCalled();
    expect(onOpen).toHaveBeenCalledOnce();
  });
});
