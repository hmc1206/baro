// 개념 노트 형광펜: Obsidian 문법 ==문장== 으로 노트 원문에 저장하고, 화면에서는 <mark>로 보여 줌
// 화면에 보이는 글자가 원문 어디인지 짝지어 찾고, 굵은 글씨·링크에 반쯤 걸치면 그 부분을 통째로 넣어 감쌈

const FRONT = /^---\n[\s\S]*?\n---\n/;
const MARK = /==(?=\S)(?:[^=\n]|=(?!=))+?(?<=\S)==/g; // 안쪽에 == 없음, 양 끝이 공백이 아님

// 코드 블록(```) 밖의 줄에만 f를 적용
function outsideCode(md: string, f: (line: string) => string): string {
  let fence = "";
  return md.split("\n").map(l => {
    const m = /^\s*(```|~~~)/.exec(l);
    if (m) { fence = !fence ? m[1] : fence === m[1] ? "" : fence; return l; }
    return fence ? l : f(l);
  }).join("\n");
}

// 인라인 코드·링크 주소 안의 ==는 형광펜이 아니므로 같은 길이의 다른 글자로 가림
const mask = (l: string) => l.replace(/(`+)(?!`).*?[^`]\1(?!`)|\]\([^)\s]*\)/g, m => "x".repeat(m.length));
type Range = [number, number];
const marksIn = (l: string): Range[] => [...mask(l).matchAll(MARK)].map(m => [m.index!, m.index! + m[0].length]);

// 화면용: ==글== → <mark>글</mark> (안쪽 마크다운은 그대로 읽힘)
export const renderMarks = (md: string) => outsideCode(md, l =>
  marksIn(l).reverse().reduce((t, [s, e]) => `${t.slice(0, s)}<mark>${t.slice(s + 2, e - 2)}</mark>${t.slice(e)}`, l));

// 견줄 때 빼는 글자: 공백과 꾸밈 기호 (화면과 원문이 서로 다를 수 있음)
const SKIP = /[\s*_`~\\=]/;
const keyOf = (s: string) => [...s].filter(c => !SKIP.test(c)).join("");

// 원문 한 줄에서 화면에 보이는 글자와 그 원문 위치. 링크 주소·위키링크 대상·HTML 태그는 안 보이는 글자
function visible(l: string): { key: string; at: number[] } {
  const hide = new Set<number>();
  const drop = (a: number, b: number) => { for (let i = a; i < b; i++) hide.add(i); };
  const code = [...l.matchAll(CODE)].map(m => [m.index!, m.index! + m[0].length]);
  const each = (re: RegExp, f: (m: RegExpMatchArray, i: number) => void) => {
    for (const m of l.matchAll(re)) if (!code.some(([a, b]) => m.index! >= a && m.index! < b)) f(m, m.index!);
  };
  each(WIKI, (m, i) => {
    const end = i + m[0].length - 2;
    const from = m[2] !== undefined ? end - m[2].length : i + m[0].indexOf("[[") + 2 + m[1].lastIndexOf("/") + 1;
    const to = m[2] !== undefined ? end : i + m[0].indexOf("[[") + 2 + m[1].length;
    drop(i, from); drop(to, end + 2);
  });
  each(LINK, (m, i) => { drop(i, i + 1); drop(i + 1 + m[1].length, i + m[0].length); });
  each(/<\/?[a-zA-Z][^>]*>/g, (m, i) => drop(i, i + m[0].length));
  let key = "";
  const at: number[] = [];
  for (let i = 0; i < l.length; i++) if (!hide.has(i) && !SKIP.test(l[i])) { key += l[i]; at.push(i); }
  return { key, at };
}
const CODE = /(`+)(?!`).*?[^`]\1(?!`)/g;
const WIKI = /!?\[\[([^\]|#\\]+)(?:#[^\]|\\]*)?(?:\\?\|([^\]]+))?\]\]/g;
const LINK = /(?<!\[)\[([^[\]]+)\]\([^)]*\)/g;

// 꾸밈에 반쯤 걸친 범위를 꾸밈 전체로 넓힘. 코드·위키링크는 안쪽에 ==를 못 넣으므로 늘 통째로
function widen(l: string, r: Range): Range {
  const m0 = mask(l);
  const parts: { s: number; e: number; pad: number; tail: number; whole: boolean }[] = [];
  const add = (re: RegExp, src: string, f: (m: RegExpMatchArray) => { pad: number; tail: number; whole: boolean }) => {
    for (const m of src.matchAll(re)) parts.push({ s: m.index!, e: m.index! + m[0].length, ...f(m) });
  };
  add(CODE, l, () => ({ pad: 0, tail: 0, whole: true }));
  add(WIKI, l, () => ({ pad: 0, tail: 0, whole: true }));
  add(LINK, l, m => ({ pad: 1, tail: m[0].length - 1 - m[1].length, whole: false }));
  add(/(\*\*|__|~~)(?=\S).+?(?<=\S)\1/g, m0, () => ({ pad: 2, tail: 2, whole: false }));
  add(/(?<!\*)\*(?=[^\s*])[^*]+(?<=[^\s*])\*(?!\*)|(?<![\w_])_(?=[^\s_])[^_]+(?<=[^\s_])_(?![\w_])/g, m0, () => ({ pad: 1, tail: 1, whole: false }));
  let [i, j] = r;
  for (let again = true; again;) {
    again = false;
    for (const p of parts) {
      if (j <= p.s || i >= p.e || (i <= p.s && j >= p.e)) continue;
      const a = p.s + p.pad, b = p.e - p.tail;
      if (!p.whole && i >= a && j <= b && !(i === a && j === b)) continue; // 꾸밈 안쪽 일부만
      i = Math.min(i, p.s); j = Math.max(j, p.e); again = true;
    }
  }
  return [i, j];
}

export type HlResult = { md: string } | { err: string };

// 머리말(---)과 코드 블록을 뺀 줄마다 f
function eachLine(md: string, f: (line: string, n: number) => void) {
  const skip = (FRONT.exec(md)?.[0] ?? "").split("\n").length - 1;
  let n = skip;
  const lines = md.split("\n");
  let fence = "";
  for (; n < lines.length; n++) {
    const m = /^\s*(```|~~~)/.exec(lines[n]);
    if (m) { fence = !fence ? m[1] : fence === m[1] ? "" : fence; continue; }
    if (!fence) f(lines[n], n);
  }
}
const withLine = (md: string, n: number, line: string) => md.split("\n").map((l, i) => i === n ? line : l).join("\n");

// 고른 글을 ==로 감쌈. 머리말(---)·코드 블록은 건드리지 않음
export function addHighlight(md: string, picked: string): HlResult {
  const want = keyOf(picked);
  if (!want) return { err: "칠할 글을 골라 주세요" };
  if (/\n/.test(picked.trim())) return { err: "한 문단 안에서만 칠할 수 있어요" };
  const hits: { n: number; line: string; r: Range }[] = [];
  eachLine(md, (line, n) => {
    const v = visible(line);
    for (let k = v.key.indexOf(want); k >= 0; k = v.key.indexOf(want, k + 1))
      hits.push({ n, line, r: [v.at[k], v.at[k + want.length - 1] + 1] });
  });
  if (!hits.length) return { err: "이 부분은 칠할 수 없어요 (코드 블록이나 표의 여러 칸은 안 돼요)" };
  if (hits.length > 1) return { err: "같은 글이 노트에 여러 번 있어서 칠할 수 없어요. 조금 더 길게 골라 주세요" };
  const { n, line, r } = hits[0];
  // 공부 카드가 "## What" 같은 칸 제목을 그대로 읽으므로 제목에는 표시를 넣지 않음
  if (/^#{1,2}\s/.test(line)) return { err: "제목은 칠할 수 없어요" };
  const [i, j] = widen(line, r);
  if (marksIn(line).some(([s, e]) => i < e && j > s)) return { err: "이미 칠한 부분과 겹쳐요" };
  const out = `${line.slice(0, i)}==${line.slice(i, j)}==${line.slice(j)}`;
  if (!marksIn(out).some(([s, e]) => s === i && e === j + 4)) return { err: "이 부분은 칠할 수 없어요" };
  return { md: withLine(md, n, out) };
}

// 칠한 부분 지우기: 화면에 보이는 글이 같은 ==…== 를 찾아 ==만 뗌
export function removeHighlight(md: string, shown: string): HlResult {
  const want = keyOf(shown);
  const hits: { n: number; line: string; r: Range }[] = [];
  eachLine(md, (line, n) => marksIn(line).forEach(([s, e]) => {
    if (visible(line.slice(s + 2, e - 2)).key === want) hits.push({ n, line, r: [s, e] });
  }));
  if (hits.length !== 1) return { err: hits.length ? "같은 형광펜이 여러 개라 지울 수 없어요. Obsidian에서 지워 주세요" : "지울 형광펜을 찾지 못했어요" };
  const { n, line, r: [s, e] } = hits[0];
  return { md: withLine(md, n, line.slice(0, s) + line.slice(s + 2, e - 2) + line.slice(e)) };
}

// 형광펜 표시만 뗀 글 (노트 글의 형식을 읽는 곳에서 씀)
export const stripMarks = (l: string) =>
  marksIn(l).reverse().reduce((t, [s, e]) => t.slice(0, s) + t.slice(s + 2, e - 2) + t.slice(e), l);

// 화면용: [[노트|이름]] → **이름** (코드 안은 그대로). 원문을 그대로 그리는 바탕화면 개념 노트에서 씀
export const wikiNames = (md: string) => outsideCode(md, l => {
  const code = [...l.matchAll(CODE)].map(m => [m.index!, m.index! + m[0].length]);
  return l.replace(WIKI, (m: string, a: string, b: string | undefined, i: number) =>
    code.some(([s, e]) => i >= s && i < e) ? m : `**${b ?? a.split("/").pop()}**`);
});
