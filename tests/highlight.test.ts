import { test } from "node:test";
import assert from "node:assert/strict";
import { addHighlight, removeHighlight, renderMarks } from "../src/app/highlight.ts";

const NOTE = "---\ntitle: TCP\n---\n# TCP\n\n연결을 맺을 때 세 번 주고받아요.\n\n**신뢰성**을 보장해요.\n";

test("고른 글을 ==로 감싸고 머리말은 그대로", () => {
  const r = addHighlight(NOTE, "세 번 주고받아요");
  assert.ok("md" in r);
  assert.ok(r.md.includes("연결을 맺을 때 ==세 번 주고받아요==."));
  assert.ok(r.md.startsWith("---\ntitle: TCP\n---\n"));
});
test("원문에 없거나(꾸밈에 걸침) 여러 번 있거나 겹치면 안 칠함", () => {
  assert.ok("err" in addHighlight(NOTE, "신뢰성을 보장"));
  assert.ok("err" in addHighlight("가나 가나", "가나"));
  const once = addHighlight(NOTE, "세 번 주고받아요");
  assert.ok("md" in once && "err" in addHighlight(once.md, "주고받아요."));
  assert.ok("err" in addHighlight(NOTE, "   "));
});
test("지우기는 ==만 떼고, 꾸밈이 있어도 보이는 글로 찾음", () => {
  const r = removeHighlight("앞 ==**굵게** 칠함== 뒤", "굵게 칠함");
  assert.deepEqual(r, { md: "앞 **굵게** 칠함 뒤" });
  assert.ok("err" in removeHighlight("==가== ==가==", "가"));
});
test("화면용 <mark>, 코드 블록 안은 그대로", () => {
  assert.equal(renderMarks("a ==b== c"), "a <mark>b</mark> c");
  assert.equal(renderMarks("```\nx == y == z\n```"), "```\nx == y == z\n```");
  assert.equal(renderMarks("a == b"), "a == b");
  assert.equal(renderMarks("a == b == c"), "a == b == c");
  assert.equal(renderMarks("==가== ==나=="), "<mark>가</mark> <mark>나</mark>");
});
