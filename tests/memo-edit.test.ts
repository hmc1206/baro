import { test } from "node:test";
import assert from "node:assert/strict";
import { isNoteLink, itemsOf, editTextOf, editBlockOf, listBlock, cmdBlock, RECORD } from "../src/app/memo.ts";

// 저장된 기록 → 고칠 글 → 다시 저장하면 원래 모양 그대로
const round = (sec: string, block: string) => {
  const it = itemsOf(block.split("\n"))[0];
  const { text, time } = editTextOf(it, sec);
  return { text, back: editBlockOf(sec, text, time) };
};

test("메모 고치기: 저장된 모양과 고칠 글이 서로 돌아온다", () => {
  const daily = "- 14:05 첫 줄\n  둘째 줄";
  assert.deepEqual(round("daily", daily), { text: "첫 줄\n둘째 줄", back: daily });
  const learn = listBlock("배운 것\n이어서");
  assert.deepEqual(round(RECORD.learn, learn), { text: "배운 것\n이어서", back: learn });
  const one = cmdBlock("nslookup example.com");
  assert.deepEqual(round(RECORD.cmd, one), { text: "nslookup example.com", back: one });
  const multi = cmdBlock("cd web\nls -a");
  assert.deepEqual(round(RECORD.cmd, multi), { text: "cd web\nls -a", back: multi });
});

test("메모 고치기: Daily 시각은 그대로 두고 글만 바뀐다", () => {
  const it = itemsOf(["- 09:30 옛 글"])[0];
  const { time } = editTextOf(it, "daily");
  assert.equal(editBlockOf("daily", "새 글\n둘째", time), "- 09:30 새 글\n  둘째");
});

test("완료 기준 증거: 빈 줄이 있어도 한 항목이고, 고쳐도 날짜는 그대로", () => {
  const block = listBlock("2026-12-27 폼 검증\n\n- 서버\n  - 다시");
  const items = itemsOf([...block.split("\n"), "", "- 2026-12-28 둘째", ""]);
  assert.equal(items.length, 2);
  assert.equal(items[0].text, block);
  const e = editTextOf(items[0], "노트별 검증");
  assert.deepEqual(e, { time: "2026-12-27", text: "폼 검증\n\n- 서버\n  - 다시" });
  assert.equal(editBlockOf("노트별 검증", e.text, e.time), block);
});
test("커리큘럼 노트의 증거 줄이 내 노트 링크뿐인지", () => {
  assert.ok(isNoteLink("2026-12-27 [[P01-004-http-message 노트별 검증]]"));
  assert.ok(!isNoteLink("2026-12-27 [[목차]] 참고") && !isNoteLink("2026-12-27 해 봄"));
});
