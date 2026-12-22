import test from "node:test";
import assert from "node:assert/strict";
import { addPractice, hidePractice, practicePaths, removePractice } from "../src/app/practice.ts";

const NOTE = "---\ntitle: HTTP\n---\n# HTTP\n\n## 내 기록\n\n### 배운 점\n- 하나\n  이어서\n\n## 관련\n[[목차]]\n";
const A = "/Users/me/연습 (1)/fetch[1].js", B = "/Volumes/Disk/lab";

test("내 기록 칸 끝에 넣고, 빼면 원문 그대로", () => {
  const a = addPractice(NOTE, A);
  assert.ok(a.includes("  이어서\n\n### 실습 코드\n- [fetch\\[1\\].js](file:///Users/me/"));
  assert.ok(a.endsWith("\n\n## 관련\n[[목차]]\n"));
  const ab = addPractice(a, B);
  assert.deepEqual(practicePaths(ab), [A, B]);
  assert.equal(addPractice(ab, A), ab);
  assert.equal(removePractice(ab, B), a);
  assert.equal(removePractice(a, A), NOTE);
});
test("내 기록 칸이 없으면 만들고, 코드 블록 안의 제목은 무시", () => {
  const md = "# 글\n```\n### 실습 코드\n```\n";
  const a = addPractice(md, B);
  assert.equal(a, "# 글\n```\n### 실습 코드\n```\n\n## 내 기록\n\n### 실습 코드\n- [lab](file:///Volumes/Disk/lab)\n");
  assert.deepEqual(practicePaths(a), [B]);
});
test("한글 자모가 나뉜(NFD) 경로도 같은 파일로 보고, 경로는 그대로 돌려줌", () => {
  const p = "/Users/me/실습.py".normalize("NFD"), a = addPractice(NOTE, p);
  assert.deepEqual(practicePaths(a), [p]);
  assert.equal(addPractice(a, p.normalize("NFC")), a);
  assert.equal(removePractice(a, p.normalize("NFC")), NOTE);
});
test("칸에 직접 쓴 글은 지우지 않고 화면에서도 숨기지 않음", () => {
  const a = addPractice(NOTE, B).replace("### 실습 코드\n", "### 실습 코드\n메모\n");
  assert.equal(hidePractice(a), a);
  assert.ok(removePractice(a, B).includes("### 실습 코드\n메모\n"));
  assert.ok(!hidePractice(addPractice(NOTE, B)).includes("실습 코드"));
});
