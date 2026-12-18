// 바탕화면 "할 일" 화면: 그날 계획 전체를 카드 격자로
// 왼쪽 = 한 달 달력(날짜를 누르면 그날로), 오른쪽 = 다음 할 일 · 그날 순서, 아래 = 요약 · 시간 정해진 일정 · 밀린 일 · 다가오는 일
import { type ReactNode, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { TodoCopy } from "./TodoCopy";
import { TodoDetail } from "./TodoDetail";
import { AttChips, AttSearch, useTodoFiles } from "./TodoFiles";
import { type CalDb, type CalEvent, appUrl, isTimetree, timeOf } from "../app/calendar";
import type { Ledger } from "../app/ledger";
import { LedgerBox } from "./Ledger";

const md = (s: string) => `${+s.slice(5, 7)}/${+s.slice(8, 10)}`;
const openNotion = (e: CalEvent) => invoke("open_url", { url: appUrl(e) });

export function TodoBoard({ list, pos, setAt, cur, today, rel, dayName, left, late: lateAll, upcoming, loading, dbOf, toggleDone, error, setDay, addInput, calendar, onMsg, ledger, ledgerMark, ledgerWage, ledgerRemove, ledgerWageTitle, ledgerMissing, ledgerAddMissing, monthOf }: {
  list: CalEvent[]; pos: number; setAt: (n: number) => void; cur: CalEvent | undefined; today: string; rel: string; dayName: string; left: number;
  late: CalEvent[]; upcoming: CalEvent[]; loading: boolean; dbOf: (e: CalEvent) => CalDb | undefined; toggleDone: (e: CalEvent) => void; error: string | null;
  setDay: (d: string) => void; addInput: ReactNode; calendar: ReactNode; onMsg: (m: string) => void;
  ledger: Ledger; ledgerMark: (e: CalEvent, on: boolean) => void; ledgerWage: (id: string, wage: number | null) => void; ledgerRemove: (id: string) => void; monthOf: string;
  ledgerWageTitle: (title: string, wage: number | null) => void; ledgerMissing: number; ledgerAddMissing: () => void;
}) {
  const done = list.length - left;
  const files = useTodoFiles(cur && !list.includes(cur) ? [...list, cur] : list);
  const [attOpen, setAttOpen] = useState(false);
  useEffect(() => setAttOpen(false), [cur?.id]);
  const curFiles = cur ? files.map[cur.id] ?? [] : [];
  // 밀린 일 칸: 이미 그날 순서에 들어 있는 것은 빼고 (오늘을 보면 밀린 일이 순서 맨 위에 있음)
  const late = lateAll.filter(e => !list.includes(e));
  const canDone = (e: CalEvent) => e.done !== null && !!dbOf(e)?.done_prop;
  const timed = list.filter(e => e.start.length > 10).sort((a, b) => a.start.localeCompare(b.start));
  const nowHm = new Date().toTimeString().slice(0, 5);
  // 요약 숫자를 누르면 그 목록을 카드 위에 펼침 (같은 숫자를 다시 누르거나 ✕·Esc로 닫음)
  const [peek, setPeek] = useState<"left" | "done" | "late" | null>(null);
  useEffect(() => {
    if (!peek) return;
    const key = (ev: KeyboardEvent) => { if (ev.key === "Escape") { ev.stopPropagation(); setPeek(null); } };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [peek]);
  const peekList = peek === "left" ? list.filter(e => !e.done) : peek === "done" ? list.filter(e => e.done) : peek === "late" ? lateAll : [];
  const peekName = { left: "남은 일", done: "완료한 일", late: "밀린 일" };
  // 목록에서 누르면: 그날 순서에 있으면 "다음 할 일"로, 아니면(다른 날 밀린 일) 그 날짜로
  const pick = (e: CalEvent) => { const i = list.indexOf(e); if (i >= 0) setAt(i); else setDay(e.start.slice(0, 10)); setPeek(null); };
  const stat = (k: "left" | "done" | "late", n: number, label: string, warn = false) => (
    <button className={[warn && "warn", peek === k && "on"].filter(Boolean).join(" ")} onClick={() => setPeek(p => p === k ? null : k)} title={`${label} 목록 보기`}>
      <b>{n}</b><span>{label}</span>
    </button>);
  const tag = (e: CalEvent, i: number) => i === pos ? "지금" : i === pos + 1 ? "다음" : e.start.slice(0, 10) < today ? "밀림" : timeOf(e);
  return (
    <main className="dk-board">
      {/* 한 달 전체: 일정이 있는 날에 표시, 날짜·일정을 누르면 오른쪽이 그날 계획으로 */}
      <section className="dk-cal dk-glass">{calendar}</section>

      {/* 다음 할 일: 고른 할 일을 크게 + 바로 할 동작 */}
      <section className="dk-next dk-glass">
        <div className="dk-next-k"><b>다음 할 일</b>{list.length > 0 && <span>{pos + 1} / {list.length}</span>}<em>{rel !== dayName ? `${rel} · ${dayName}` : dayName}</em></div>
        {loading ? <><span className="dk-skel" style={{ fontSize: 30 }} /><span className="dk-skel sm" /></> : error ? <p className="dk-empty">{error}</p> : cur ? <>
          <h2 className={cur.done ? "done" : ""}>{cur.title}</h2>
          <p className="dk-next-sub">{cur.start.slice(0, 10) < today ? `밀림 · ${md(cur.start)}부터` : timeOf(cur)}{cur.end && cur.end.slice(0, 10) !== cur.start.slice(0, 10) && ` ~ ${md(cur.end)}`} · {cur.account} · {cur.db}</p>
          <div className="dk-next-acts">
            {canDone(cur) && <button className="dk-btn primary" onClick={() => toggleDone(cur)}>{cur.done ? "완료 취소" : "완료 →"}</button>}
            <button className="dk-btn" onClick={() => openNotion(cur)}>{isTimetree(cur) ? "TimeTree에서 열기" : "노션에서 열기"}</button>
            {!isTimetree(cur) && <TodoCopy ev={cur} today={today} onMsg={onMsg} onDone={setDay} move />}
            {!isTimetree(cur) && <TodoCopy ev={cur} today={today} onMsg={onMsg} onDone={setDay} />}
            {list.length > 1 && <button className="dk-link" onClick={() => setAt((pos + 1) % list.length)}>나중에</button>}
          </div>
          <div className="dk-att">
            <AttChips files={curFiles} onRemove={p => files.remove(cur.id, p)} />
            {!attOpen && <button className="dk-att-add" onClick={() => setAttOpen(true)} title="파일 찾기로 이 할 일에 파일을 연결해요 (이 Mac에만 저장)">＋ 파일 연결</button>}
          </div>
          {attOpen && <AttSearch linked={curFiles.map(f => f.path)} onPick={p => files.add(cur.id, p)} onClose={() => setAttOpen(false)} />}
          {!isTimetree(cur) && <TodoDetail ev={cur} onOpen={() => openNotion(cur)} />}
        </> : <h2 className="dk-none">{rel} 할 일이 없어요</h2>}
      </section>

      {/* 요약: 남은 · 완료 · 밀린 + 진행 막대 */}
      <section className="dk-sum dk-glass">
        <div className="dk-box-k"><b>{rel} 요약</b></div>
        <div className="dk-stats">
          {stat("left", left, "남은 일")}
          {stat("done", done, "완료")}
          {stat("late", lateAll.length, "밀린 일", lateAll.length > 0)}
        </div>
        {peek && <div className="dk-sum-list">
          <div className="dk-box-k"><b>{rel !== "오늘" && peek !== "late" ? `${rel} ` : ""}{peekName[peek]}</b><em>{peekList.length}</em>
            <button className="dk-x" onClick={() => setPeek(null)} title="닫기 (Esc)">✕</button></div>
          <ul className="dk-rows small">
            {peekList.map(e => (
              <li key={e.id} className={e.done ? "done" : ""} onClick={() => pick(e)}>
                <i style={{ background: e.color || "var(--accent)" }} />
                <span className="dk-lt">{e.title}</span>
                <span className="dk-lm">{peek === "late" ? `${md(e.start)}부터 · ` : ""}{e.account} · {e.db}</span>
                <button className="dk-mini" onClick={ev => { ev.stopPropagation(); openNotion(e); }}>열기</button>
              </li>
            ))}
            {!peekList.length && <li className="dk-blank">{peek === "done" ? "아직 끝낸 일이 없어요" : peek === "late" ? "밀린 일이 없어요" : "남은 일이 없어요"}</li>}
          </ul>
        </div>}
        <div className="dk-bar"><i style={{ width: `${list.length ? (done / list.length) * 100 : 0}%` }} /></div>
      </section>

      {/* 그날 순서: 누르면 위 "다음 할 일"로, 오른쪽에 열기·완료 */}
      <section className="dk-plan dk-glass">
        <div className="dk-box-k"><b>{rel} 순서</b><span>위에서부터 차례로 · 누르면 다음 할 일로</span><em>{done}/{list.length} 완료</em></div>
        <ul className="dk-rows">
          {list.map((e, i) => (
            <li key={e.id} className={`${i === pos ? "on" : ""}${e.done ? " done" : ""}`} onClick={() => setAt(i)}>
              <span className="dk-tag">{tag(e, i)}</span>
              <i style={{ background: e.color || "var(--accent)" }} />
              <span className="dk-lt">{e.title}</span>
              {!!files.map[e.id]?.length && <span className="dk-att-n" title={`연결된 파일 ${files.map[e.id].length}개`}>📎{files.map[e.id].length}</span>}
              <span className="dk-lm">{e.account} · {e.db}</span>
              {!isTimetree(e) && <TodoCopy ev={e} today={today} onMsg={onMsg} onDone={setDay} small move />}
              {!isTimetree(e) && <TodoCopy ev={e} today={today} onMsg={onMsg} onDone={setDay} small />}
              <button className="dk-mini" onClick={ev => { ev.stopPropagation(); openNotion(e); }}>열기</button>
              <button className="dk-check" disabled={!canDone(e)} title={e.done ? "완료 취소" : "완료"} onClick={ev => { ev.stopPropagation(); toggleDone(e); }}>{e.done ? "✓" : ""}</button>
            </li>
          ))}
          {!list.length && !error && !loading && <li className="dk-blank">아래에 적으면 노션에 바로 추가돼요</li>}
        </ul>
        {addInput}
      </section>

      {/* 시간 정해진 일정: 세로 타임라인, 지난 시각은 흐리게. ₩을 누르면 알바 가계부에 넣기·빼기, 아래는 이 달 가계부 */}
      <section className="dk-time dk-glass">
        <div className="dk-box-k"><b>시간 정해진 일정 · 알바 가계부</b><em>{timed.length}</em></div>
        <ol className="dk-tl">
          {timed.map(e => (
            <li key={e.id} className={rel === "오늘" && e.start.slice(11, 16) < nowHm ? "past" : ""} onClick={() => setAt(list.indexOf(e))}>
              <time>{e.start.slice(11, 16)}</time><span>{e.title}</span>
              <button className={`dk-paybtn${ledger[e.id] ? " on" : ""}`} title={ledger[e.id] ? "알바 가계부에서 빼기" : "알바 가계부에 넣기 (시작·끝 시각으로 일한 시간 계산)"}
                onClick={ev => { ev.stopPropagation(); ledgerMark(e, !ledger[e.id]); }}>₩</button>
            </li>
          ))}
          {!timed.length && <li className="dk-blank">시간이 정해진 일이 없어요</li>}
        </ol>
        <LedgerBox ledger={ledger} ym={monthOf} onWage={ledgerWage} onRemove={ledgerRemove} onWageTitle={ledgerWageTitle} missing={ledgerMissing} onAddMissing={ledgerAddMissing} />
      </section>

      {/* 밀린 일 + 다가오는 일: 날짜를 누르면 그날로 */}
      <section className="dk-soon dk-glass">
        <div className="dk-box-k"><b>밀린 일 · 다가오는 일</b><em>{late.length + upcoming.length}</em></div>
        <ul className="dk-rows small">
          {late.map(e => (
            <li key={e.id} className="late" onClick={() => setDay(today)}>
              <span className="dk-tag">밀림</span><span className="dk-lt">{e.title}</span><span className="dk-lm">{md(e.start)}</span>
            </li>
          ))}
          {upcoming.map(e => (
            <li key={e.id} onClick={() => setDay(e.start.slice(0, 10))}>
              <span className="dk-tag">{md(e.start)}</span><span className="dk-lt">{e.title}</span><span className="dk-lm">{timeOf(e)}</span>
            </li>
          ))}
          {!late.length && !upcoming.length && <li className="dk-blank">일주일 안에 남은 일이 없어요</li>}
        </ul>
      </section>
    </main>
  );
}
