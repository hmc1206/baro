import test from "node:test";
import assert from "node:assert/strict";
import { studied } from "../src/app/studied.ts";
import type { Doc } from "../src/notes.ts";

const doc = (body: string, type = "concept") => ({ body, meta: { type } }) as unknown as Doc;
const EMPTY = "# 개념\n\n## Explain | 완료 기준과 복습 질문\n- [ ] **말로 설명**: 60초\n  - 힌트\n\n## 내 기록\n\n### 배운 점\n\n### 막힌 점과 해결\n- \n\n### 사용한 명령어\n```bash\n```\n";

test("빈 틀만 있으면 공부 기록이 아님", () => assert.equal(studied(doc(EMPTY)), false));
test("기록 칸·메모·실습 코드·증거 중 하나라도 있으면 공부 기록", () => {
  assert.ok(studied(doc(EMPTY.replace("### 배운 점\n", "### 배운 점\n- URL은 상대와 절대가 있음\n"))));
  assert.ok(studied(doc(EMPTY.replace("```bash\n", "```bash\ngit log\n"))));
  assert.ok(studied(doc(`${EMPTY}\n### 메모\n- 2026-12-26 10:00 적음\n`)));
  assert.ok(studied(doc(`${EMPTY}\n### 실습 코드\n- [a.js](file:///tmp/a.js)\n`)));
  assert.ok(studied(doc(EMPTY.replace("  - 힌트", "  - 2026-11-23 인터넷은 통신망"))));
});
test("커리큘럼 노트가 아니면 메모가 있어도 제외", () => assert.equal(studied(doc("### 메모\n- 글\n", "project")), false));
test("내 공부 노트는 공부 기록이고, 그 노트 링크만 남은 커리큘럼 노트는 아님", () => {
  assert.ok(studied(doc("# 배운 점\n", "study-note")));
  assert.equal(studied(doc(EMPTY.replace("  - 힌트", "  - 2026-12-27 [[P01-004 말로 설명]]"))), false);
});
