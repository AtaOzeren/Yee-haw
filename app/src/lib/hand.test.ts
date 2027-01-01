/// <reference types="node" />
// Node's own types serve the tests only; the panel runs in the browser and keeps to vite/client.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { poseOf, type Pose } from "./hand.ts";

/** Without chats to send or riders to add, the hand holds fewer cards. */
const HAND_SIZES = [3, 4, 5];

function handOf(cardCount: number): Pose[] {
  return Array.from({ length: cardCount }, (_, index) => poseOf(index, cardCount));
}

describe("the hand of cards", () => {
  test("a single card stands straight", () => {
    assert.deepEqual(poseOf(0, 1), { leanDegrees: 0, dropPx: 0 });
  });

  test("the middle card of an odd hand stands straight", () => {
    assert.deepEqual(poseOf(2, 5), { leanDegrees: 0, dropPx: 0 });
  });

  for (const cardCount of HAND_SIZES) {
    test(`${cardCount} cards mirror each other around the middle`, () => {
      const hand = handOf(cardCount);
      const mirrored = [...hand].reverse();
      hand.forEach((pose, index) => {
        assert.equal(pose.leanDegrees + (mirrored[index]?.leanDegrees ?? NaN), 0);
        assert.equal(pose.dropPx, mirrored[index]?.dropPx);
      });
    });

    test(`${cardCount} cards lean further to the right one after another`, () => {
      const leans = handOf(cardCount).map((pose) => pose.leanDegrees);
      assert.deepEqual(leans, [...leans].sort((left, right) => left - right));
      assert.equal(new Set(leans).size, cardCount);
    });

    test(`${cardCount} cards never rise above the middle of the hand`, () => {
      assert.ok(handOf(cardCount).every((pose) => pose.dropPx >= 0));
    });
  }
});
