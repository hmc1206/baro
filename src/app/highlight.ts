// 개념 노트 형광펜: Obsidian 문법 ==문장== 으로 노트 원문에 저장하고, 화면에서는 <mark>로 보여 줌
// 원문에서 고른 글을 찾아 감싸는 방식이라, 원문에 글 그대로 한 번만 있을 때만 칠함 (굵은 글씨·링크에 걸치면 못 찾음)

const FRONT = /^---\n[\s\S]*?\n---\n/;
const MARK = /==(?=\S)((?:[^=\n]|=(?!=))+?)(?<=\S)==/g; // 안쪽에 == 없음, 양 끝이 공백이 아님

// 코드 블록(```) 밖의 줄에만 f를 적용
function outsideCode(md: string, f: (line: string) => string): string {
  let fence = "";
  return md.split("\n").map(l => {
    const m = /^\s*(```|~~~)/.exec(l);
    if (m) { fence = !fence ? m[1] : fence === m[1] ? "" : fence; return l; }
    return fence ? l : f(l);
  }).join("\n");
}

// 화면용: ==글== → <mark>글</mark> (안쪽 마크다운은 그대로 읽힘)
export const renderMarks = (md: string) => outsideCode(md, l => l.replace(MARK, "<mark>$1</mark>"));

// 비교용으로 마크다운 꾸밈(**, *, `, ==)을 뺀 글
const plain = (s: string) => s.replace(/\*\*|__|[*`]|==/g, "").replace(/\s+/g, " ").trim();

function all(hay: string, needle: string): number[] {
  const at: number[] = [];
  for (let i = hay.indexOf(needle); i >= 0; i = hay.indexOf(needle, i + 1)) at.push(i);
  return at;
}

export type HlResult = { md: string } | { err: string };

// 고른 글을 ==로 감쌈. 머리말(---) 안은 건드리지 않음
export function addHighlight(md: string, picked: string): HlResult {
  const text = picked.replace(/\s+/g, " ").trim();
  if (!text) return { err: "칠할 글을 골라 주세요" };
  if (/\n/.test(picked.trim())) return { err: "한 문단 안에서만 칠할 수 있어요" };
  const head = FRONT.exec(md)?.[0] ?? "";
  const body = md.slice(head.length);
  const at = all(body, text);
  if (at.length === 0) return { err: "이 부분은 칠할 수 없어요 (굵은 글씨·링크에 걸쳐 있으면 안 돼요)" };
  if (at.length > 1) return { err: "같은 글이 노트에 여러 번 있어서 칠할 수 없어요. 조금 더 길게 골라 주세요" };
  const i = at[0], j = i + text.length;
  // 이미 칠한 부분 안이거나 겹치면 그대로
  const line0 = body.lastIndexOf("\n", i) + 1, line1 = (body.indexOf("\n", j) + 1 || body.length + 1) - 1;
  for (const m of body.slice(line0, line1).matchAll(MARK)) {
    const s = line0 + (m.index ?? 0), e = s + m[0].length;
    if (i < e && j > s) return { err: "이미 칠한 부분과 겹쳐요" };
  }
  return { md: head + body.slice(0, i) + "==" + text + "==" + body.slice(j) };
}

// 칠한 부분 지우기: 화면에 보이는 글(꾸밈 뺀 글)이 같은 ==…== 를 찾아 ==만 뗌
export function removeHighlight(md: string, shown: string): HlResult {
  const want = plain(shown);
  const head = FRONT.exec(md)?.[0] ?? "";
  const body = md.slice(head.length);
  const hits = [...body.matchAll(MARK)].filter(m => plain(m[1]) === want);
  if (hits.length !== 1) return { err: hits.length ? "같은 형광펜이 여러 개라 지울 수 없어요. Obsidian에서 지워 주세요" : "지울 형광펜을 찾지 못했어요" };
  const m = hits[0], i = m.index ?? 0;
  return { md: head + body.slice(0, i) + m[1] + body.slice(i + m[0].length) };
}
