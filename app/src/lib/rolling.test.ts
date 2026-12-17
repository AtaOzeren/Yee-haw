/// <reference types="node" />
// Node's own types serve the tests only; the panel runs in the browser and keeps to vite/client.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { ROLL_SPEED_PX_PER_S, rollAcross, WEED_SIZE_PX } from "./rolling.ts";

/** The window's default, smallest and a roomy width, from src-tauri/tauri.conf.json. */
const DEFAULT_WIDTH_PX = 940;
const MIN_WIDTH_PX = 380;
const WIDE_WIDTH_PX = 1400;
const WIDTHS_PX = [MIN_WIDTH_PX, DEFAULT_WIDTH_PX, WIDE_WIDTH_PX];

const TOLERANCE = 1e-9;

function assertClose(actual: number, expected: number): void {
  assert.ok(Math.abs(actual - expected) < TOLERANCE, `expected ${expected}, got ${actual}`);
}

function distanceCovered(crossingSeconds: number): number {
  return crossingSeconds * ROLL_SPEED_PX_PER_S;
}

describe("rollAcross", () => {
  test("rolls past the far edge of the trail instead of stopping partway", () => {
    for (const width of WIDTHS_PX) {
      const { crossingSeconds } = rollAcross(width);
      assertClose(distanceCovered(crossingSeconds), width + WEED_SIZE_PX);
    }
  });

  test("crosses the default window in under three seconds", () => {
    const { crossingSeconds } = rollAcross(DEFAULT_WIDTH_PX);
    assertClose(crossingSeconds, (DEFAULT_WIDTH_PX + WEED_SIZE_PX) / ROLL_SPEED_PX_PER_S);
    assert.ok(crossingSeconds < 3);
  });

  test("takes longer on a wider trail, keeping the same speed", () => {
    const narrow = rollAcross(MIN_WIDTH_PX).crossingSeconds;
    const middle = rollAcross(DEFAULT_WIDTH_PX).crossingSeconds;
    const wide = rollAcross(WIDE_WIDTH_PX).crossingSeconds;
    assert.ok(narrow < middle && middle < wide);
  });

  test("turns once for every circumference it covers, so it rolls without slipping", () => {
    const { turnSeconds } = rollAcross(DEFAULT_WIDTH_PX);
    assertClose(turnSeconds * ROLL_SPEED_PX_PER_S, Math.PI * WEED_SIZE_PX);
  });

  test("turns at the same rate on every width", () => {
    const reference = rollAcross(DEFAULT_WIDTH_PX).turnSeconds;
    for (const width of WIDTHS_PX) assertClose(rollAcross(width).turnSeconds, reference);
  });

  test("crosses only its own width while the trail has no usable width", () => {
    for (const width of [0, -12, Number.NaN, Number.POSITIVE_INFINITY]) {
      const { crossingSeconds, turnSeconds } = rollAcross(width);
      assertClose(distanceCovered(crossingSeconds), WEED_SIZE_PX);
      assert.ok(Number.isFinite(turnSeconds) && turnSeconds > 0);
    }
  });
});
