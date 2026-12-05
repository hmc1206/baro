import { test } from "node:test";
import assert from "node:assert/strict";
import { rank, score, type Doc } from "../src/notes.ts";

const doc = (name: string, p: Partial<Doc> = {}): Doc => ({ name, category: "", summary: "", aliases: [], related: [], markdown: "", body: "", examples: [], file: `/${name}.md`, stub: false, meta: {}, ...p } as Doc);

test("single words and phrases keep their old tiers", () => {
  assert.ok(score(doc("chmod"), "chmod") > score(doc("chmod 정리"), "chmod"));
  assert.ok(score(doc("a", { aliases: ["권한"] }), "권한") > score(doc("b", { summary: "권한 바꾸기" }), "권한"));
  assert.equal(score(doc("x"), "없는말"), 0);
});

test("multi-word query: names covering half the words beat body-only matches", () => {
  const byName = doc("디스크 용량 - df vs du");
  const byBody = doc("검색 품질", { body: "df du 차이를 평가셋으로 잰다" });
  assert.deepEqual(rank([byBody, byName], "df du 차이").map(d => d.name), ["디스크 용량 - df vs du", "검색 품질"]);
});

test("multi-word query: at least half the words must be in the note", () => {
  const d = doc("유틸리티 타입", { body: "Partial Pick Omit" });
  assert.ok(score(d, "타입스크립트 partial pick omit") > 0);
  assert.equal(score(d, "타입스크립트 리액트 훅 상태"), 0);
});

test("a note is also found by its file name when the title differs", () => {
  const d = doc("개인 비행 로봇 설계 기초 조사", { file: "/공학/드론.md" });
  assert.ok(score(d, "드론") >= 280);
  assert.ok(score(d, "드론 공학") > 0);
});
