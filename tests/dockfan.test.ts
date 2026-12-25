import test from "node:test";
import assert from "node:assert/strict";
import { magnify, topChip, turnTo, share } from "../src/desktop/features.ts";

test("원형 메뉴: 어느 쪽으로 몇 바퀴 돌려도 맨 위 칩 번호가 맞음", () => {
  assert.deepEqual([0, 10, 11, -1, -12, 25].map(p => topChip(p, 11)), [0, 10, 0, 10, 10, 3]);
});

test("원형 메뉴: 고른 칩까지 가까운 쪽으로 돎", () => {
  assert.equal(turnTo(0, 10, 11), -1);
  assert.equal(turnTo(0, 3, 11), 3);
  assert.equal(turnTo(22, 1, 11), 23);
  for (let p = -15; p < 15; p++) for (let i = 0; i < 11; i++) { const t = turnTo(p, i, 11); assert.equal(topChip(t, 11), i); assert.ok(Math.abs(t - p) <= 5.5); }
});

test("확대: 바로 밑이 가장 크고 멀면 원래 크기", () => {
  assert.equal(magnify(0), 1.5);
  assert.ok(magnify(52) < 1.3 && magnify(52) > 1.1);
  assert.ok(magnify(200) < 1.001);
});

test("모든 앱 카드는 화면 밖으로 나가지 않음", () => {
  assert.equal(share(300, 400, 1000), .5);
  assert.equal(share(-50, 400, 1000), 0);
  assert.equal(share(900, 400, 1000), 1);
  assert.equal(share(100, 700, 600), 0); // 화면이 카드보다 작음
});
