// The pace of the tumbleweed that rolls along the trail while a request runs. It crosses the
// whole trail, from hidden past the left edge to hidden past the right one, at the same speed
// however wide the window is, and turns as fast as a wheel rolling without slipping would.

/** The tumbleweed's drawn width and height, in CSS pixels. */
export const WEED_SIZE_PX = 26;

/** How fast it crosses the trail, in CSS pixels per second. */
export const ROLL_SPEED_PX_PER_S = 350;

export interface Roll {
  /** Seconds for one crossing of the trail. */
  crossingSeconds: number;
  /** Seconds for one full turn: each turn carries it one circumference further. */
  turnSeconds: number;
}

/** The roll across a trail of this width; a width not yet measured counts as zero. */
export function rollAcross(trailWidthPx: number): Roll {
  const trailWidth = Number.isFinite(trailWidthPx) ? Math.max(trailWidthPx, 0) : 0;
  const crossingPx = trailWidth + WEED_SIZE_PX;
  const circumferencePx = Math.PI * WEED_SIZE_PX;
  return {
    crossingSeconds: crossingPx / ROLL_SPEED_PX_PER_S,
    turnSeconds: circumferencePx / ROLL_SPEED_PX_PER_S,
  };
}
