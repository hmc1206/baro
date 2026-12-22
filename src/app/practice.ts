// 실습 코드 연결: 개념 노트 "## 내 기록" 아래 "### 실습 코드" 칸에 "- [이름](file:///경로)" 줄로 저장
// 코드는 복사하지 않고 위치만 적음 (Obsidian에서도 눌러서 열 수 있음)

const TITLE = "### 실습 코드";
const ITEM = /^- \[(?:\\.|[^\]\\])*\]\(<?file:\/\/([^)>]+)>?\)/;

const hrefOf = (path: string) => "file://" + path.split("/").map(encodeURIComponent).join("/").replace(/[()']/g, c => "%" + c.charCodeAt(0).toString(16).toUpperCase());
const nameOf = (path: string) => (path.replace(/\/+$/, "").split("/").pop() || path).normalize("NFC").replace(/[[\]\\]/g, "\\$&");
const pathOf = (line: string): string | null => {
  const m = ITEM.exec(line);
  if (!m) return null;
  try { return decodeURIComponent(m[1]); } catch { return null; }
};
const same = (a: string, b: string) => a.normalize("NFC") === b.normalize("NFC");

// 코드 블록 밖의 제목 줄 (번호, 단계)
function heads(lines: string[]): { i: number; level: number }[] {
  const out: { i: number; level: number }[] = [];
  let fence = "";
  lines.forEach((l, i) => {
    const f = /^\s*(```|~~~)/.exec(l)?.[1];
    if (f) { fence = !fence ? f : fence === f ? "" : fence; return; }
    const h = fence ? null : /^(#{1,6})\s/.exec(l);
    if (h) out.push({ i, level: h[1].length });
  });
  return out;
}
// title 칸의 [제목 줄, 끝). 끝 = 같거나 더 큰 다음 제목
function section(lines: string[], title: string): [number, number] | null {
  const hs = heads(lines), k = hs.findIndex(h => lines[h.i].trimEnd() === title);
  if (k < 0) return null;
  return [hs[k].i, hs.slice(k + 1).find(h => h.level <= hs[k].level)?.i ?? lines.length];
}
const lastFilled = (lines: string[], a: number, b: number) => { let i = b - 1; while (i > a && !lines[i].trim()) i--; return i; };

export function practicePaths(md: string): string[] {
  const lines = md.split("\n"), s = section(lines, TITLE);
  return s ? lines.slice(s[0] + 1, s[1]).flatMap(l => pathOf(l) ?? []) : [];
}

export function addPractice(md: string, path: string): string {
  if (practicePaths(md).some(p => same(p, path))) return md;
  const lines = md.split("\n"), item = `- [${nameOf(path)}](${hrefOf(path)})`;
  const s = section(lines, TITLE);
  if (s) { lines.splice(lastFilled(lines, s[0], s[1]) + 1, 0, item); return lines.join("\n"); }
  const rec = section(lines, "## 내 기록");
  if (rec) { lines.splice(lastFilled(lines, rec[0], rec[1]) + 1, 0, "", TITLE, item); return lines.join("\n"); }
  return `${md.trimEnd()}\n\n## 내 기록\n\n${TITLE}\n${item}\n`;
}

// 연결 줄(과 그 아래 들여쓴 줄)만 지움. 칸이 비면 제목도 지움
export function removePractice(md: string, path: string): string {
  const lines = md.split("\n"), s = section(lines, TITLE);
  if (!s) return md;
  const i = lines.findIndex((l, n) => n > s[0] && n < s[1] && same(pathOf(l) ?? "", path));
  if (i < 0) return md;
  let j = i + 1;
  while (j < s[1] && /^\s+\S/.test(lines[j])) j++;
  lines.splice(i, j - i);
  const end = s[1] - (j - i);
  if (lines.slice(s[0] + 1, end).every(l => !l.trim())) {
    const from = s[0] > 0 && !lines[s[0] - 1].trim() ? s[0] - 1 : s[0];
    lines.splice(from, s[0] + 1 - from);
  }
  return lines.join("\n");
}

// 화면 본문에서는 이 칸을 뺌 (아래 "실습 코드" 줄에 따로 보임). 연결 말고 다른 글이 있으면 그대로 둠
export function hidePractice(md: string): string {
  const lines = md.split("\n"), s = section(lines, TITLE);
  if (!s || lines.slice(s[0] + 1, s[1]).some(l => l.trim() && !pathOf(l))) return md;
  lines.splice(s[0], s[1] - s[0]);
  return lines.join("\n");
}
