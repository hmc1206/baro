// 할 일을 다른 날로 복사: 작은 팝오버에서 날짜를 고르면 같은 노션 DB에 새 페이지로 (시각·기간 길이 유지, 완료는 미완료)
// 팝오버는 body에 띄워(카드의 overflow에 안 잘림) 기준 위치 아래·왼쪽 정렬, 화면 밖이면 위·왼쪽으로 뒤집음
import { type KeyboardEvent as KEv, type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { type CalEvent, copyRange, dayLabel, notionRange, shiftYmd, whenLabel } from "../app/calendar";

export type Anchor = { left: number; top: number; right: number; bottom: number }; // 화면 좌표 (우클릭 위치는 한 점)
const GAP = 6, MARGIN = 8;

// 팝오버 공통: 기준 위치에 맞춰 놓고, Esc·바깥 클릭이면 닫음
function usePop(anchor: Anchor, onClose: () => void, ignore?: RefObject<HTMLElement | null>) {
  const pop = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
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
  return { pop, style: { left: pos?.left ?? 0, top: pos?.top ?? 0, visibility: pos ? "visible" as const : "hidden" as const } };
}

// 날짜·시각 바꾸기: 같은 노션 페이지의 날짜만 고침. 시각을 비우면 하루 종일, 끝 시각이 시작보다 이르면 다음 날 끝
export function MovePopover({ ev, anchor, ignore, onMsg, onClose, onDone }: {
  ev: CalEvent; anchor: Anchor; ignore?: RefObject<HTMLElement | null>; onMsg: (m: string) => void; onClose: () => void; onDone?: (to: string) => void;
}) {
  const [date, setDate] = useState(ev.start.slice(0, 10));
  const [time, setTime] = useState(ev.start.length > 10 ? ev.start.slice(11, 16) : "");
  const [endTime, setEndTime] = useState(ev.end && ev.end.length > 10 ? ev.end.slice(11, 16) : "");
  const [busy, setBusy] = useState(false);
  const { pop, style } = usePop(anchor, onClose, ignore);
  // 여러 날 하루 종일 일정은 날짜를 옮겨도 기간 길이 유지
  const span = !time && ev.end && ev.end.length <= 10 && ev.end.slice(0, 10) > ev.start.slice(0, 10) ? copyRange(ev.start.slice(0, 10), ev.end.slice(0, 10), date).end : null;
  const todo = { title: ev.title, date, time: time || null,
    end: time && endTime ? { date: endTime > time ? date : shiftYmd(date, 1), time: endTime } : span ? { date: span, time: null } : null };
  const save = async () => {
    if (!date || busy) return;
    setBusy(true);
    try {
      await invoke("notion_edit", { account: ev.account, page: ev.id, dbId: ev.db_id, title: ev.title, ...notionRange(todo, new Date().getTimezoneOffset()) });
      onMsg(`✓ ${ev.title} → ${whenLabel(todo)}`);
      emit("cal-changed").catch(() => {});
      onDone?.(date);
      onClose();
    } catch (e) { onMsg(`바꾸지 못했어요: ${String(e).replace(/^Error: /, "")}`); setBusy(false); }
  };
  const enter = (e: KEv) => { if (e.key === "Enter" && !e.nativeEvent.isComposing) save(); };
  return createPortal(
    <div ref={pop} className="dk-copy-pop dk-glass" style={style} onClick={e => e.stopPropagation()}>
      <div className="dk-copy-k">날짜·시각 바꾸기 · {ev.title}</div>
      <div className="dk-copy-quick">
        {[["하루 앞", -1], ["하루 뒤", 1], ["한 주 뒤", 7]].map(([l, n]) => <button key={l} disabled={busy} onClick={() => setDate(shiftYmd(date, n as number))}>{l}</button>)}
      </div>
      <div className="dk-copy-row">
        <input className="dk-add dk-copy-date" type="date" value={date} onChange={e => setDate(e.target.value)} onKeyDown={enter} />
      </div>
      {time && <div className="dk-copy-row">
        <input className="dk-add dk-copy-date" type="time" value={time} title="시작 시각" onChange={e => setTime(e.target.value)} onKeyDown={enter} />
        <span className="dk-tilde">~</span>
        <input className="dk-add dk-copy-date" type="time" value={endTime} title="끝 시각 (비우면 없음)" onChange={e => setEndTime(e.target.value)} onKeyDown={enter} />
      </div>}
      <div className="dk-copy-row">
        <button className="dk-link" onClick={() => time ? (setTime(""), setEndTime("")) : setTime("09:00")}>{time ? "하루 종일로" : "+ 시각 넣기"}</button>
        <span className="dk-repn">{whenLabel(todo)}</span>
        <button className="dk-btn primary" disabled={!date || busy} onClick={save}>{busy ? "저장 중…" : "저장"}</button>
      </div>
    </div>, document.body);
}

export function CopyPopover({ ev, today, anchor, ignore, onMsg, onClose, onDone }: {
  ev: CalEvent; today: string; anchor: Anchor; ignore?: RefObject<HTMLElement | null>; onMsg: (m: string) => void; onClose: () => void; onDone?: (to: string) => void;
}) {
  // 기준 날: 앞으로 있을 일정이면 그 일정 날(그 달이 바로 보이게), 지난·오늘 일정이면 오늘
  const base = ev.start.slice(0, 10) > today ? ev.start.slice(0, 10) : today;
  const [date, setDate] = useState(() => shiftYmd(base, 1));
  const [body, setBody] = useState(true);
  const [busy, setBusy] = useState(false);
  const { pop, style } = usePop(anchor, onClose, ignore);
  const from = ev.start.slice(0, 10);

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
    <div ref={pop} className="dk-copy-pop dk-glass" style={style} onClick={e => e.stopPropagation()}>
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
export function TodoCopy({ ev, today, onMsg, small, onDone, move }: { ev: CalEvent; today: string; onMsg: (m: string) => void; small?: boolean; onDone?: (to: string) => void; move?: boolean }) {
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
      {move
        ? small ? <button className="dk-mini dk-copy-mini" onClick={toggle} title="날짜·시각 바꾸기">옮기기</button> : <button className="dk-btn" onClick={toggle}>날짜·시각 바꾸기</button>
        : small ? <button className="dk-mini dk-copy-mini" onClick={toggle} title="다른 날로 복사">복사</button> : <button className="dk-btn" onClick={toggle}>다른 날로 복사</button>}
      {anchor && move && <MovePopover ev={ev} anchor={anchor} ignore={wrap} onMsg={onMsg} onDone={onDone} onClose={() => setAnchor(null)} />}
      {anchor && !move && <CopyPopover ev={ev} today={today} anchor={anchor} ignore={wrap} onMsg={onMsg} onDone={onDone} onClose={() => setAnchor(null)} />}
    </span>
  );
}
