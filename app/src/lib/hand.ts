// How the cards of the menu are held: fanned evenly around the middle of the hand, each one
// leaning further and sitting a little lower the further out it is.

const LEAN_DEGREES_PER_PLACE = 4;
const DROP_PX_AT_FIRST_PLACE = 2.25;

export interface Pose {
  leanDegrees: number;
  dropPx: number;
}

/** The pose of the card at `index`, counted from the left, in a hand of `cardCount` cards. */
export function poseOf(index: number, cardCount: number): Pose {
  const middle = (cardCount - 1) / 2;
  const placesFromMiddle = index - middle;
  return {
    leanDegrees: placesFromMiddle * LEAN_DEGREES_PER_PLACE,
    dropPx: placesFromMiddle ** 2 * DROP_PX_AT_FIRST_PLACE,
  };
}
