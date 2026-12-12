// 알바 가계부 칸: "시간 정해진 일정" 아래에 이 달(고른 날의 달) 번 돈·일한 시간과 지난달 비교, 자세히 펼치면 일정마다 시급 입력
import { useState } from "react";
import { type Ledger, monthSum, monthEntries, prevYm, won, hrs, hoursOf } from "../app/ledger";

export function LedgerBox({ ledger, ym, onWage, onRemove, onWageTitle, missing, onAddMissing }: {
  ledger: Ledger; ym: string; onWage: (id: string, wage: number | null) => void; onRemove: (id: string) => void;
  onWageTitle: (title: string, wage: number | null) => void; missing: number; onAddMissing: () => void;
}) {
  const [titleWage, setTitleWage] = useState<Record<string, string>>({});
  const [open, setOpen] = useState(false);
  const cur = monthSum(ledger, ym), prev = monthSum(ledger, prevYm(ym));
  const m = +ym.slice(5, 7), pm = +prevYm(ym).slice(5, 7);
  if (!cur.count && !prev.count) return <p className="dk-ledger-empty">일정 옆 ₩을 누르거나, 추가할 때 "₩ 알바"를 켜면 알바 가계부에 들어가요</p>;
  const diff = cur.pay - prev.pay;
  const rows = monthEntries(ledger, ym);
  // 이 달에 시급이 빈 알바 제목들: 제목마다 시급을 한 번 넣으면 같은 제목 전부에 적용
  const needWage = [...new Set(rows.filter(([, e]) => e.wage === null).map(([, e]) => e.title))];
  const applyTitle = (t: string) => { const v = Math.round(+(titleWage[t] ?? "")); if (v > 0) { onWageTitle(t, v); setTitleWage(w => ({ ...w, [t]: "" })); } };
  return (
    <div className="dk-ledger">
      <div className="dk-ledger-sum" onClick={() => setOpen(o => !o)} title="눌러서 일정별 시급 보기·입력">
        <div><span>{m}월 알바</span><b>{won(cur.pay)}</b><em>{hrs(cur.hours)} · {cur.count}번</em></div>
        <div className="prev"><span>{pm}월</span><b>{won(prev.pay)}</b><em>{hrs(prev.hours)}{prev.pay > 0 && cur.pay > 0 ? ` · ${diff >= 0 ? "+" : "−"}${won(Math.abs(diff))}` : ""}</em></div>
      </div>
      {needWage.map(t => <div key={t} className="dk-ledger-wage">
        <span>{t} 시급을 넣으면 금액이 계산돼요</span>
        <input type="number" min={0} step={10} placeholder="시급(원)" value={titleWage[t] ?? ""} onChange={ev => setTitleWage(w => ({ ...w, [t]: ev.target.value }))}
          onKeyDown={ev => { if (ev.key === "Enter") applyTitle(t); }} />
        <button className="dk-btn" onClick={() => applyTitle(t)}>모두 적용</button>
      </div>)}
      {missing > 0 && <div className="dk-ledger-wage"><span>같은 제목 알바 일정 {missing}개가 가계부 밖에 있어요</span><button className="dk-btn" onClick={onAddMissing}>모두 넣기</button></div>}
      {cur.noTime > 0 && <p className="dk-ledger-warn" onClick={() => setOpen(true)}>끝 시각 없음 {cur.noTime}건 (노션에서 끝 시각을 넣어 주세요)</p>}
      {open && <ul className="dk-ledger-list">
        {rows.map(([id, e]) => {
          const h = hoursOf(e);
          return <li key={id}>
            <span className="d">{+e.start.slice(5, 7)}/{+e.start.slice(8, 10)} {e.start.slice(11, 16)}</span>
            <span className="t">{e.title}</span>
            <span className="h">{h === null ? "시간?" : hrs(h)}</span>
            <input type="number" min={0} step={10} placeholder="시급" defaultValue={e.wage ?? ""} key={`${id}-${e.wage}`} title="시급(원) · Enter나 다른 곳을 누르면 저장"
              onKeyDown={ev => { if (ev.key === "Enter") (ev.target as HTMLInputElement).blur(); }}
              onBlur={ev => { const v = ev.target.value.trim(); const w = v ? Math.max(0, Math.round(+v)) : null; if (w !== e.wage && (w === null || Number.isFinite(w))) onWage(id, w); }} />
            <span className="p">{h !== null && e.wage !== null ? won(Math.round(h * e.wage)) : "—"}</span>
            <button className="dk-x" title="가계부에서 빼기 (일정은 그대로)" onClick={() => onRemove(id)}>✕</button>
          </li>;
        })}
        {!rows.length && <li className="dk-blank">{m}월에는 알바가 없어요</li>}
      </ul>}
    </div>
  );
}
