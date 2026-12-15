// How views and pop-ups come and go. Svelte runs these in JavaScript, so the reduced-motion rule
// in app.css cannot stop them: each one checks the system setting itself and is then instant.

import { backOut, cubicIn, cubicOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";

/** Svelte hands each transition the element it moves; these moves never need it. */
type Transition = (node: Element) => TransitionConfig;

interface Move {
  duration: number;
  delay?: number;
  easing?: (t: number) => number;
  /** Style at `shown` (1 = in place, 0 = gone); `hidden` is 1 − shown. */
  css: (shown: number, hidden: number) => string;
}

function move({ duration, delay = 0, easing = cubicOut, css }: Move): TransitionConfig {
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  return reduced ? { duration: 0, css } : { duration, delay, easing, css };
}

/** The board steps back while another page takes its place. */
export const boardOut: Transition = () =>
  move({
    duration: 180,
    easing: cubicIn,
    css: (shown) => `opacity: ${shown}; transform: scale(${0.98 + 0.02 * shown})`,
  });

/** The board comes back into view, rising a little. */
export const boardIn: Transition = () =>
  move({
    duration: 320,
    delay: 80,
    css: (shown, hidden) => `opacity: ${shown}; transform: translateY(${12 * hidden}px)`,
  });

/** A page tossed onto the board: it drops in tilted and settles flat with a small bounce. */
export const tossIn: Transition = () =>
  move({
    duration: 480,
    delay: 60,
    easing: backOut,
    css: (shown, hidden) =>
      `opacity: ${Math.min(1, shown * 2.5)}; ` +
      `transform: translateY(${-40 * hidden}px) rotate(${-3 * hidden}deg)`,
  });

/** A page lifted off the board. */
export const liftOut: Transition = () =>
  move({
    duration: 200,
    easing: cubicIn,
    css: (shown, hidden) =>
      `opacity: ${shown}; transform: translateY(${-24 * hidden}px) rotate(${2 * hidden}deg)`,
  });

/** The dim veil behind a pop-up. */
export const veil: Transition = () =>
  move({ duration: 180, css: (shown) => `opacity: ${shown}` });

/** A pop-up poster swings down from where it was nailed and settles. */
export const hangUp: Transition = () =>
  move({
    duration: 420,
    easing: backOut,
    css: (shown, hidden) =>
      `opacity: ${Math.min(1, shown * 2)}; ` +
      `transform: translateY(${-26 * hidden}px) rotate(${-4 * hidden}deg) ` +
      `scale(${0.96 + 0.04 * shown})`,
  });

/** A pop-up poster taken down: it slips a little and fades. */
export const takeDown: Transition = () =>
  move({
    duration: 170,
    easing: cubicIn,
    css: (shown, hidden) =>
      `opacity: ${shown}; transform: translateY(${10 * hidden}px) scale(${0.98 + 0.02 * shown})`,
  });
