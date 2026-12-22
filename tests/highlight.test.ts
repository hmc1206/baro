import { test } from "node:test";
import assert from "node:assert/strict";
import { wikiNames, addHighlight, removeHighlight, renderMarks } from "../src/app/highlight.ts";
import { criteriaOf, type Doc } from "../src/notes.ts";

const NOTE = "---\ntitle: TCP\n---\n# TCP\n\n연결을 맺을 때 세 번 주고받아요.\n\n**신뢰성**을 보장해요.\n";

test("고른 글을 ==로 감싸고 머리말은 그대로", () => {
  const r = addHighlight(NOTE, "세 번 주고받아요");
  assert.ok("md" in r);
  assert.ok(r.md.includes("연결을 맺을 때 ==세 번 주고받아요==."));
  assert.ok(r.md.startsWith("---\ntitle: TCP\n---\n"));
});
test("원문에 없거나 여러 번 있거나 겹치면 안 칠함", () => {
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
const add = (md: string, t: string) => { const r = addHighlight(md, t); return "md" in r ? r.md : r.err; };
test("굵은 글씨·링크·코드에 걸치면 그 부분을 통째로 넣어 칠함", () => {
  assert.equal(add("- **목표**: 문구를 설계한다.", "목표: 문구를"), "- ==**목표**: 문구를== 설계한다.");
  assert.equal(add("앞 글 **굵은 글씨** 뒤", "글 굵은"), "앞 ==글 **굵은 글씨**== 뒤");
  assert.equal(add("앞 **굵은 글씨** 뒤", "굵은 글씨"), "앞 ==**굵은 글씨**== 뒤");
  assert.equal(add("앞 **굵은 글씨** 뒤", "글씨"), "앞 **굵은 ==글씨==** 뒤");
  assert.equal(add("본문이다. ([MDN: HTTP](https://a.b/c)) 끝", "본문이다. (MDN"), "==본문이다. ([MDN: HTTP](https://a.b/c)==) 끝");
  assert.equal(add("보기 [[a/b/노트|이름]] 참고", "보기 이름"), "==보기 [[a/b/노트|이름]]== 참고");
  assert.equal(add("보기 [[a/b/노트]] 참고", "노트 참고"), "보기 ==[[a/b/노트]] 참고==");
  assert.equal(add("값은 `a == b` 이다", "값은 a == b"), "==값은 `a == b`== 이다");
});
test("꾸밈에 걸친 형광펜도 지우면 원문 그대로", () => {
  for (const [md, t] of [["- **목표**: 문구", "목표: 문"], ["본문 [MDN](https://a.b/c) 끝", "본문 MDN"], ["[[a/노트|이름]]과 `x == y`", "이름과 x == y"]]) {
    const on = add(md, t);
    assert.notEqual(on, md);
    assert.deepEqual(removeHighlight(on, t === "목표: 문" ? "목표: 문" : t), { md });
  }
});
test("코드 블록·칸 제목은 안 칠하고, 인라인 코드의 ==는 형광펜으로 안 봄", () => {
  assert.ok("err" in addHighlight("```\nabc def\n```", "abc"));
  assert.ok("err" in addHighlight("## What\n글", "What"));
  assert.equal(renderMarks("`a==b`와 `c==d`"), "`a==b`와 `c==d`");
  assert.equal(renderMarks("==값 `a == b`=="), "<mark>값 `a == b`</mark>");
});
test("완료 기준이 칠해져 있어도 라벨을 읽음", () => {
  const body = "## 완료 기준\n- [ ] ==**검증**: 결과를== 확인한다";
  const [c] = criteriaOf({ body } as Doc);
  assert.equal(c.label, "검증");
  assert.equal(c.desc, "결과를 확인한다");
  assert.equal(c.text, "==**검증**: 결과를== 확인한다"); // 저장할 때 원문과 견주는 값은 그대로
});
test("위키링크는 이름만 굵게, 코드 안은 그대로", () => {
  assert.equal(wikiNames("위치: [[a/P01|웹 기초]]의 [[b/노트]]"), "위치: **웹 기초**의 **노트**");
  assert.equal(wikiNames("`[[a|b]]`"), "`[[a|b]]`");
});
