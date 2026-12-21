// 형광펜 화면 부품: 노트 본문에서 글을 고르면 "🖍 형광펜", 칠한 곳(<mark>)을 누르면 "형광펜 지우기" 버튼을 그 위에 띄움.
// 누르면 노트 원문을 다시 읽어 ==글== 을 넣거나 빼고 저장 (바탕화면 커리큘럼·런처 공부 카드가 같이 씀)
import { type MouseEvent, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { addHighlight, removeHighlight, type HlResult } from "./highlight";

export type HlOp = (md: string) => HlResult;
type Target = { id: string; file: string } | null;

// 못 칠하면 버튼 자리에 이유를 잠깐 띄움 (화면 전체를 오류로 바꾸지 않게)
export function useHighlighter(target: Target, after: (op: HlOp) => void) {
  const [hl, setHl] = useState<{ kind: "add" | "del"; text: string; x: number; y: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<{ text: string; x: number; y: number } | null>(null);
  const fail = (text: string, at: { x: number; y: number }) => { setErr({ x: at.x, y: at.y, text }); setTimeout(() => setErr(e => e?.text === text ? null : e), 3500); };
  const onMouseUp = (e: MouseEvent<HTMLElement>) => {
    if (!target) return;
    setErr(null);
    const sel = window.getSelection();
    const text = sel?.toString() ?? "";
    if (sel && text.trim() && e.currentTarget.contains(sel.anchorNode)) {
      const r = sel.getRangeAt(0).getBoundingClientRect();
      return setHl({ kind: "add", text, x: r.left + r.width / 2, y: r.top });
    }
    const mark = (e.target as HTMLElement).closest("mark");
    if (mark) { const r = mark.getBoundingClientRect(); return setHl({ kind: "del", text: mark.textContent ?? "", x: r.left + r.width / 2, y: r.top }); }
    setHl(null);
  };
  const run = async () => {
    const h = hl, t = target;
    if (!h || !t || busy) return;
    setHl(null); window.getSelection()?.removeAllRanges();
    setBusy(true);
    try {
      const base = await invoke<string>("note_read", { id: t.id, file: t.file });
      const op: HlOp = md => h.kind === "add" ? addHighlight(md, h.text) : removeHighlight(md, h.text);
      const r = op(base);
      if ("err" in r) fail(r.err, h);
      else { await invoke("note_write", { id: t.id, file: t.file, base, content: r.md, name: "" }); after(op); }
    } catch (e) { fail(String(e).replace(/^Error: /, ""), h); }
    setBusy(false);
  };
  // 좁은 창(런처)에서도 잘리지 않게 가로 위치를 창 안으로
  const cx = (x: number) => Math.min(Math.max(x, 160), window.innerWidth - 160);
  const button = (hl || err) && createPortal(hl
    ? <button className="dk-hl-btn" style={{ left: cx(hl.x), top: hl.y }} disabled={busy}
      onMouseDown={e => e.preventDefault() /* 고른 글 유지 */} onClick={run}>{hl.kind === "add" ? "🖍 형광펜" : "형광펜 지우기"}</button>
    : <div className="dk-hl-btn err" style={{ left: cx(err!.x), top: err!.y }} onClick={() => setErr(null)}>{err!.text}</div>, document.body);
  return { onMouseUp, button, clear: () => { setHl(null); setErr(null); }, busy };
}
