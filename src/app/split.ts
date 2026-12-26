// 목록과 본문 사이 비율 (SplitBar.tsx). 값은 목록이 차지하는 %
export const SPLIT_MIN = 12, SPLIT_MAX = 88; // 한쪽이 완전히 사라져 다시 못 잡는 일이 없게
export const clampSplit = (pct: number) => Math.round(Math.max(SPLIT_MIN, Math.min(SPLIT_MAX, pct)) * 10) / 10;
// 마우스 위치 → 비율. start·size는 틀의 시작점과 길이(px)
export const splitAt = (at: number, start: number, size: number) => size > 0 ? clampSplit((at - start) / size * 100) : null;
// 저장된 값 읽기 (없거나 깨졌으면 null → CSS 기본 비율)
export function readSplit(raw: string | null): number | null {
  const n = raw === null || !raw.trim() ? NaN : Number(raw);
  return Number.isFinite(n) ? clampSplit(n) : null;
}
