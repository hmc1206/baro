// 내가 공부하며 쓴 노트인지 (그래프에서 다른 색으로 보임)
// 파트별 내 공부 노트(type: study-note, study.rs), 그리고 기록을 직접 적은 커리큘럼 노트
// 기록: 배운 점·막힌 점과 해결·사용한 명령어·메모 칸의 글, 연결한 실습 코드, 완료 기준에 단 날짜 있는 증거
import { type Doc, criteriaOf } from "../notes.ts";
import { RECORD, isNoteLink, sectionRaw } from "./memo.ts";
import { practicePaths } from "./practice.ts";

const SECTIONS = [...Object.values(RECORD), "메모"];
// 빈 목록 표시("-")·빈 코드 블록·주석만 있으면 아직 안 적은 칸
const written = (lines: string[]) => lines.join("\n").replace(/<!--[\s\S]*?-->/g, "").split("\n").some(l => !/^\s*([-*+](\s+\[.\])?|```.*|~~~.*)?\s*$/.test(l));

export const isStudyNote = (d: Doc) => d.meta.type === "study-note";

export function studied(d: Doc): boolean {
  if (isStudyNote(d)) return true;
  if (d.meta.type !== "concept" && d.meta.type !== "phase") return false;
  return SECTIONS.some(s => written(sectionRaw(d.body, s)))
    || practicePaths(d.body).length > 0
    || criteriaOf(d).some(c => c.evidence.some(e => !isNoteLink(e) && /^\d{4}-\d\d-\d\d\s+\S/.test(e)));
}
