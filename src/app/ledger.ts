// 알바 가계부 계산: 시급을 붙인 일정(Rust ledger.rs가 저장)으로 달마다 번 돈·일한 시간
import type { CalEvent } from "./calendar";

export type LedgerEntry = { title: string; start: string; end: string | null; wage: number | null };
export type Ledger = Record<string, LedgerEntry>;
export type MonthSum = { pay: number; hours: number; count: number; noWage: number; noTime: number };

// 일한 시간(시간 단위). 시작·끝 둘 다 시각이 있어야 계산 (날짜만 있으면 null)
export function hoursOf(e: { start: string; end: string | null }): number | null {
  if (e.start.length <= 10 || !e.end || e.end.length <= 10) return null;
  const h = (Date.parse(e.end) - Date.parse(e.start)) / 3_600_000;
  return Number.isFinite(h) && h > 0 ? h : null;
}

// 그 달(YYYY-MM, 시작 날짜 기준) 합계. 시급이 없거나 시간이 없는 일정은 돈에서 빼고 개수만 셈
export function monthSum(l: Ledger, ym: string): MonthSum {
  const s: MonthSum = { pay: 0, hours: 0, count: 0, noWage: 0, noTime: 0 };
  for (const e of Object.values(l)) {
    if (e.start.slice(0, 7) !== ym) continue;
    s.count++;
    const h = hoursOf(e);
    if (h === null) { s.noTime++; continue; }
    s.hours += h;
    if (e.wage === null) s.noWage++; else s.pay += Math.round(h * e.wage);
  }
  return s;
}

export const monthEntries = (l: Ledger, ym: string) =>
  Object.entries(l).filter(([, e]) => e.start.slice(0, 7) === ym).sort((a, b) => a[1].start.localeCompare(b[1].start));

export const prevYm = (ym: string) => { const [y, m] = ym.split("-").map(Number); return m === 1 ? `${y - 1}-12` : `${y}-${String(m - 1).padStart(2, "0")}`; };
export const won = (n: number) => `${n.toLocaleString("ko-KR")}원`;
export const hrs = (h: number) => `${Math.round(h * 10) / 10}시간`;

// 같은 제목으로 마지막에 넣은 시급 (새로 넣을 때 기본값)
export function wageGuess(l: Ledger, title: string): number | null {
  const same = Object.values(l).filter(e => e.title === title && e.wage !== null).sort((a, b) => b.start.localeCompare(a.start));
  return same[0]?.wage ?? null;
}

export const entryOf = (e: CalEvent, wage: number | null): LedgerEntry => ({ title: e.title, start: e.start, end: e.end, wage });
