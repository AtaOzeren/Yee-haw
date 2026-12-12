import type { ColorName } from "./api";

const TILT_STEPS = 5;
const TILT_DEGREES_PER_STEP = 0.9;

export function tintOf(color: ColorName): string {
  return `var(--tint-${color})`;
}

/** A small tilt that stays the same for an account, so the posters look pinned up by hand. */
export function tiltOf(command: string): number {
  let sum = 0;
  for (const character of command) sum += character.codePointAt(0) ?? 0;
  const step = (sum % TILT_STEPS) - Math.floor(TILT_STEPS / 2);
  return step * TILT_DEGREES_PER_STEP;
}
