import type { ColorName } from "./api";

const TILT_STEPS = 5;
const TILT_DEGREES_PER_STEP = 0.9;

/** Torn edges: how many tears along each side, and how deep they bite into the paper. */
const TEARS_ACROSS = 15;
const TEARS_DOWN = 18;
const SHALLOW_TEAR_PX = 2.6;
const DEEP_TEAR_PX = 5.5;
const DEEP_TEAR_CHANCE = 0.14;

export function tintOf(color: ColorName): string {
  return `var(--tint-${color})`;
}

/** A small tilt that stays the same for an account, so the posters look pinned up by hand. */
export function tiltOf(command: string): number {
  const step = (hash(command) % TILT_STEPS) - Math.floor(TILT_STEPS / 2);
  return step * TILT_DEGREES_PER_STEP;
}

/**
 * A ragged CSS `clip-path` for a sheet of paper. The same seed always tears the same way, so a
 * poster keeps its edges between openings of the panel.
 */
export function tornEdge(seed: string): string {
  const random = seededRandom(hash(seed));
  const tear = () =>
    random() < DEEP_TEAR_CHANCE ? DEEP_TEAR_PX * (0.6 + random() * 0.4) : SHALLOW_TEAR_PX * random();
  const points: string[] = [];
  for (let step = 0; step < TEARS_ACROSS; step += 1) {
    points.push(`${(step / TEARS_ACROSS) * 100}% ${tear()}px`);
  }
  for (let step = 0; step < TEARS_DOWN; step += 1) {
    points.push(`calc(100% - ${tear()}px) ${(step / TEARS_DOWN) * 100}%`);
  }
  for (let step = 0; step < TEARS_ACROSS; step += 1) {
    points.push(`${100 - (step / TEARS_ACROSS) * 100}% calc(100% - ${tear()}px)`);
  }
  for (let step = 0; step < TEARS_DOWN; step += 1) {
    points.push(`${tear()}px ${100 - (step / TEARS_DOWN) * 100}%`);
  }
  return `polygon(${points.join(", ")})`;
}

function hash(text: string): number {
  let value = 2166136261;
  for (const character of text) {
    value ^= character.codePointAt(0) ?? 0;
    value = Math.imul(value, 16777619);
  }
  return value >>> 0;
}

/** Mulberry32: a tiny seeded generator, so torn edges repeat exactly for the same seed. */
function seededRandom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}
