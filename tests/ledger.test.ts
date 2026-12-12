import { test } from "node:test";
import assert from "node:assert/strict";
import { hoursOf, monthSum, prevYm, wageGuess, won, type Ledger } from "../src/app/ledger.ts";

const L: Ledger = {
  a: { title: "쿠팡", start: "2026-12-01T09:00:00.000+09:00", end: "2026-12-01T13:30:00.000+09:00", wage: 10000 },
  b: { title: "쿠팡", start: "2026-12-05T21:00:00.000+09:00", end: "2026-12-06T06:00:00.000+09:00", wage: null },
  c: { title: "과외", start: "2026-12-07", end: null, wage: 30000 },
  d: { title: "쿠팡", start: "2026-11-20T09:00:00.000+09:00", end: "2026-11-20T17:00:00.000+09:00", wage: 11000 },
};

test("hours need both times", () => {
  assert.equal(hoursOf(L.a), 4.5);
  assert.equal(hoursOf(L.b), 9); // 밤샘은 다음 날까지
  assert.equal(hoursOf(L.c), null);
});
test("month sum counts pay only with wage and time", () =>
  assert.deepEqual(monthSum(L, "2026-12"), { pay: 45000, hours: 13.5, count: 3, noWage: 1, noTime: 1 }));
test("previous month", () => {
  assert.equal(prevYm("2026-12"), "2026-11");
  assert.equal(prevYm("2027-01"), "2026-12");
  assert.equal(monthSum(L, "2026-11").pay, 88000);
});
test("wage guess uses latest same title", () => {
  assert.equal(wageGuess(L, "쿠팡"), 10000);
  assert.equal(wageGuess(L, "없음"), null);
});
test("won format", () => assert.equal(won(45000), "45,000원"));
