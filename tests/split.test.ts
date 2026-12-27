import { test } from "node:test";
import assert from "node:assert/strict";
import { readSplit, splitAt, SPLIT_MAX, SPLIT_MIN } from "../src/app/split.ts";

test("splitAt: 마우스 위치를 비율로, 양 끝은 한쪽이 사라지지 않게 막음", () => {
  assert.equal(splitAt(300, 100, 400), 50);
  assert.equal(splitAt(-50, 100, 400), SPLIT_MIN);
  assert.equal(splitAt(9999, 100, 400), SPLIT_MAX);
  assert.equal(splitAt(300, 100, 0), null);
});

test("readSplit: 없거나 깨진 값은 기본 비율(null)로", () => {
  assert.equal(readSplit("63.5"), 63.5);
  assert.equal(readSplit("500"), SPLIT_MAX);
  for (const bad of [null, "", " ", "abc", "NaN"]) assert.equal(readSplit(bad), null);
});
