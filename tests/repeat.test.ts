import { test } from "node:test";
import assert from "node:assert/strict";
import { repeatDates } from "../src/app/calendar.ts";

test("고른 요일만, 시작·끝 날짜 포함", () => {
  // 2026-12-18은 금요일, 12-19 토요일
  assert.deepEqual(repeatDates("2026-12-18", "2026-12-26", [5, 6]), ["2026-12-18", "2026-12-19", "2026-12-25", "2026-12-26"]);
});
test("달·해가 바뀌어도 이어짐", () => {
  assert.deepEqual(repeatDates("2026-12-28", "2027-01-05", [1]), ["2026-12-28", "2027-01-04"]);
});
test("요일이 없거나 끝이 시작보다 앞이면 빈 목록, max개까지만", () => {
  assert.deepEqual(repeatDates("2026-12-18", "2027-01-31", []), []);
  assert.deepEqual(repeatDates("2026-12-18", "2026-12-01", [5]), []);
  assert.equal(repeatDates("2026-01-01", "2027-12-31", [0, 1, 2, 3, 4, 5, 6], 60).length, 60);
});
