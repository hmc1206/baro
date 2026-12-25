// 바탕화면 기능 목록: 바탕화면 아래 줄(Desktop)과 어디서나 나오는 독의 아치 메뉴(FloatDock)가 같이 씀
import type { PanelId } from "./layout";

export type View = "home" | "todo" | "study";
export const SCREENS: { id: View; icon: string; label: string }[] = [{ id: "home", icon: "home", label: "홈" }, { id: "todo", icon: "tasks", label: "할 일" }, { id: "study", icon: "curriculum", label: "커리큘럼" }];
export const DOCK: { action: string; icon: string; label: string; panel?: PanelId }[] = [
  { action: "baro", icon: "search", label: "검색" },
  { action: "files", icon: "folder", label: "파일 찾기", panel: "files" },
  { action: "memo", icon: "memo", label: "빠른 메모", panel: "memo" },
  { action: "calendar", icon: "daily", label: "캘린더", panel: "calendar" }, // ↗로 런처 달력 화면 (수정·삭제)
  { action: "clipboard", icon: "clip", label: "클립보드", panel: "clipboard" },
  { action: "graph", icon: "graph", label: "노트 · 그래프", panel: "notes" },
  { action: "window", icon: "max", label: "창 · 시스템", panel: "window" },
  { action: "ai", icon: "ai", label: "AI에게 묻기", panel: "ai" },
];

// 원형 메뉴: 돌린 칸 수(pos, 끝없이 늘고 줆)일 때 맨 위에 온 칩의 번호
export const topChip = (pos: number, n: number) => ((pos % n) + n) % n;
// i번 칩을 맨 위로 보내는 가장 가까운 pos (반 바퀴 넘게 돌지 않게)
export function turnTo(pos: number, i: number, n: number): number {
  const d = topChip(i - pos, n);
  return pos + (d > n / 2 ? d - n : d);
}

// 마우스와의 거리(px) → 아이콘 배율. 바로 밑이 가장 크고 옆으로 갈수록 부드럽게 줄어듦
export const magnify = (distance: number, max = 1.5) => 1 + (max - 1) * Math.exp(-((distance / 58) ** 2));

// 카드 자리를 남는 공간에 대한 비율로 (0: 왼쪽·위 끝, 1: 오른쪽·아래 끝). 화면 밖으로는 못 나감
export const share = (px: number, size: number, room: number) => room <= size ? 0 : Math.min(1, Math.max(0, px / (room - size)));
