// 할 일을 다른 날로 복사: 작은 팝오버에서 날짜를 고르면 같은 노션 DB에 새 페이지로 (시각·기간 길이 유지, 완료는 미완료)
// 팝오버는 body에 띄워(카드의 overflow에 안 잘림) 기준 위치 아래·왼쪽 정렬, 화면 밖이면 위·왼쪽으로 뒤집음
import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { type CalEvent, copyRange, dayLabel, shiftYmd } from "../app/calendar";

export type Anchor = { left: number; top: number; right: number; bottom: number }; // 화면 좌표 (우클릭 위치는 한 점)
const GAP = 6, MARGIN = 8;

export function CopyPopover({ ev, today, anchor, ignore, onMsg, onClose, onDone }: {
  ev: CalEvent; today: string; anchor: Anchor; ignore?: RefObject<HTMLElement | null>; onMsg: (m: string) => void; onClose: () => void; onDone?: (to: string) => void;
}) {
  // 기준 날: 앞으로 있을 일정이면 그 일정 날(그 달이 바로 보이게), 지난·오늘 일정이면 오늘
  const base = ev.start.slice(0, 10) > today ? ev.start.slice(0, 10) : today;
  const [date, setDate] = useState(() => shiftYmd(base, 1));
  const [body, setBody] = useState(true);
  const [busy, setBusy] = useState(false);
  const pop = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const from = ev.start.slice(0, 10);

  useLayoutEffect(() => {
    const el = pop.current;
    if (!el) return;
    const { width: w, height: h } = el.getBoundingClientRect();
    const vw = window.innerWidth, vh = window.innerHeight;
    let top = anchor.bottom + GAP;
    if (top + h > vh - MARGIN) top = Math.max(MARGIN, anchor.top - GAP - h); // 아래가 모자라면 위로
    let left = anchor.left;
    if (left + w > vw - MARGIN) left = Math.max(MARGIN, anchor.right - w); // 오른쪽이 모자라면 왼쪽으로
    setPos({ left, top });
  }, [anchor]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); onClose(); } };
    const down = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!pop.current?.contains(t) && !ignore?.current?.contains(t)) onClose();
    };
    window.addEventListener("keydown", key, true);
    window.addEventListener("pointerdown", down, true);
    return () => { window.removeEventListener("keydown", key, true); window.removeEventListener("pointerdown", down, true); };
  }, [ignore, onClose]);

  const run = async (to: string) => {
    if (!to || busy) return;
    const r = copyRange(ev.start, ev.end, to);
    setBusy(true);
    try {
      const warn = await invoke<string | null>("notion_copy", { account: ev.account, page: ev.id, dbId: ev.db_id, title: ev.title, ...r, withBody: body });
      onMsg(warn ?? `✓ ${dayLabel(to)}에 복사: ${ev.title}`);
      emit("cal-changed").catch(() => {});
      onDone?.(to); // 복사한 날(그 달)로 이동
      onClose();
    } catch (e) { onMsg(`복사하지 못했어요: ${String(e).replace(/^Error: /, "")}`); setBusy(false); }
  };
  const quick: [string, string][] = base === today
    ? [["내일", shiftYmd(today, 1)], ["모레", shiftYmd(today, 2)], ["다음 주 같은 요일", shiftYmd(from, 7)]]
    : [["다음 날", shiftYmd(base, 1)], ["이틀 뒤", shiftYmd(base, 2)], ["다음 주 같은 요일", shiftYmd(from, 7)]];
  return createPortal(
    <div ref={pop} className="dk-copy-pop dk-glass" style={{ left: pos?.left ?? 0, top: pos?.top ?? 0, visibility: pos ? "visible" : "hidden" }} onClick={e => e.stopPropagation()}>
      <div className="dk-copy-k">어느 날로 복사할까요? · {ev.title}</div>
      <div className="dk-copy-quick">
        {quick.map(([l, d]) => <button key={l} disabled={busy} onClick={() => run(d)} title={dayLabel(d)}>{l}</button>)}
      </div>
      <div className="dk-copy-row">
        <input className="dk-add dk-copy-date" type="date" value={date} onChange={e => setDate(e.target.value)}
          onKeyDown={e => { if (e.key === "Enter" && !e.nativeEvent.isComposing) run(date); }} />
        <button className="dk-btn primary" disabled={!date || busy} onClick={() => run(date)}>{busy ? "복사 중…" : "복사"}</button>
      </div>
      <label className="dk-copy-opt"><input type="checkbox" checked={body} onChange={e => setBody(e.target.checked)} /> 세부사항(본문)도 같이</label>
    </div>, document.body);
}

// 버튼 + 팝오버 (다음 할 일 카드·순서 행)
export function TodoCopy({ ev, today, onMsg, small, onDone }: { ev: CalEvent; today: string; onMsg: (m: string) => void; small?: boolean; onDone?: (to: string) => void }) {
  const [anchor, setAnchor] = useState<Anchor | null>(null);
  const wrap = useRef<HTMLSpanElement>(null);
  useEffect(() => { setAnchor(null); }, [ev.id]);
  const toggle = () => {
    if (anchor) return setAnchor(null);
    const r = wrap.current!.getBoundingClientRect();
    setAnchor({ left: r.left, top: r.top, right: r.right, bottom: r.bottom });
  };
  return (
    <span className="dk-copy" ref={wrap} onClick={e => e.stopPropagation()}>
      {small
        ? <button className="dk-mini dk-copy-mini" onClick={toggle} title="다른 날로 복사">복사</button>
        : <button className="dk-btn" onClick={toggle}>다른 날로 복사</button>}
      {anchor && <CopyPopover ev={ev} today={today} anchor={anchor} ignore={wrap} onMsg={onMsg} onDone={onDone} onClose={() => setAnchor(null)} />}
    </span>
  );
}
