// 목록과 본문 사이 경계선: 끌면 비율이 바뀌고, 두 번 누르면 원래 비율로
// 화면(id)마다, 위아래(좁은 창)·좌우(넓은 창)마다 따로 기억. 비율은 .split의 CSS 변수로 넘김
import { useLayoutEffect, useRef, type PointerEvent } from "react";
import { readSplit, splitAt } from "./split";

type Dir = "row" | "col";
const keyOf = (id: string, dir: Dir) => `baro.split.${id}.${dir}`;
const read = (id: string, dir: Dir) => { try { return readSplit(localStorage.getItem(keyOf(id, dir))); } catch { return null; } };
const put = (box: HTMLElement, dir: Dir, v: number | null) => v === null ? box.style.removeProperty(`--split-${dir}`) : box.style.setProperty(`--split-${dir}`, `${v}%`);

export function SplitBar({ id }: { id: string }) {
  const bar = useRef<HTMLDivElement>(null);
  const drag = useRef<{ dir: Dir; off: number; v: number | null } | null>(null); // off: 잡은 곳과 경계선 시작점의 차이
  useLayoutEffect(() => {
    const box = bar.current!.parentElement!;
    put(box, "row", read(id, "row")); put(box, "col", read(id, "col"));
    return () => { put(box, "row", null); put(box, "col", null); };
  }, [id]);
  const dirOf = (box: HTMLElement): Dir => getComputedStyle(box).flexDirection === "column" ? "col" : "row";
  const save = (dir: Dir, v: number | null) => {
    try { if (v === null) localStorage.removeItem(keyOf(id, dir)); else localStorage.setItem(keyOf(id, dir), String(v)); } catch { /* 저장 못 해도 이번 화면에서는 유지 */ }
    bar.current!.parentElement!.querySelector(".row.on")?.scrollIntoView({ block: "nearest" }); // 목록이 줄어도 고른 항목은 보이게
  };
  const down = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const el = e.currentTarget, dir = dirOf(el.parentElement!), r = el.getBoundingClientRect();
    el.setPointerCapture(e.pointerId);
    drag.current = { dir, off: dir === "col" ? e.clientY - r.top : e.clientX - r.left, v: null };
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current, box = e.currentTarget.parentElement!;
    if (!d) return;
    const r = box.getBoundingClientRect();
    const v = d.dir === "col" ? splitAt(e.clientY - d.off, r.top, r.height) : splitAt(e.clientX - d.off, r.left, r.width);
    if (v !== null) { d.v = v; put(box, d.dir, v); }
  };
  const end = () => { const d = drag.current; drag.current = null; if (d && d.v !== null) save(d.dir, d.v); };
  const reset = () => { const box = bar.current!.parentElement!, dir = dirOf(box); put(box, dir, null); save(dir, null); };
  // mousedown을 막아 끌어도 입력창 포커스 유지
  return <div ref={bar} className="split-bar" role="separator" aria-label="목록과 본문 비율 조절" title="끌어서 비율 조절 · 두 번 누르면 원래대로"
    onMouseDown={e => e.preventDefault()} onPointerDown={down} onPointerMove={move} onPointerUp={end} onPointerCancel={end} onDoubleClick={reset} />;
}
