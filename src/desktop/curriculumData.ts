// 바탕화면 커리큘럼 화면의 데이터 계산 (화면 없이 테스트할 수 있게 분리)
import { byStage, conceptsOf, nextUp, setConceptState, type Concept, type Doc, type NoteSearch } from "../notes";

export type Field = { key: string; search: NoteSearch; name: string; stages: Doc[]; done: number; total: number; unit: string; stage: string; hub: string };
export type Next = { field: string; search: NoteSearch; d: Doc };

export const isDone = (s?: string) => s === "완료" || s === "done";
export const isDoing = (s?: string) => s === "학습 중" || s === "doing";

// 분야 하나의 진행: 개념 체크박스가 있으면 개념 수, 없으면(보안처럼) 단계 수
export function fieldProgress(stages: Doc[]): { done: number; total: number; unit: string; stage: string } {
  const sorted = [...stages].sort(byStage);
  const cs = sorted.flatMap(conceptsOf).filter(c => c.hubIndex >= 0);
  const cur = sorted.find(s => !isDone(s.meta.status)) ?? sorted[sorted.length - 1];
  const stage = cur?.heading ?? cur?.name ?? "";
  return cs.length
    ? { done: cs.filter(c => isDone(c.status)).length, total: cs.length, unit: "개념", stage }
    : { done: sorted.filter(s => isDone(s.meta.status)).length, total: sorted.length, unit: "단계", stage };
}

// 개념 하나의 상태·복습일을 메모리의 데이터에 반영 (파일을 고친 뒤 다시 읽지 않고 화면만 새로 계산)
export function applyConcept(fields: Field[], c: Concept, p: { status?: string; review?: string }, today?: string): { fields: Field[]; next: Next[]; concept?: Concept } {
  let concept: Concept | undefined;
  const out = fields.map(f => {
    if (!f.stages.some(st => st.file === c.hubFile && conceptsOf(st).some(x => x.hubIndex === c.hubIndex && x.hubText === c.hubText))) return f;
    const stages = f.stages.map(st => {
      if (st.file !== c.hubFile || !conceptsOf(st).some(x => x.hubIndex === c.hubIndex && x.hubText === c.hubText)) return st;
      const ns = setConceptState(st, c, p);
      concept = conceptsOf(ns).find(x => x.hubIndex === c.hubIndex);
      return ns;
    });
    return { ...f, stages, ...fieldProgress(stages) };
  });
  const next: Next[] = [];
  for (const id of new Set(out.map(f => f.search.id))) {
    const mine = out.filter(f => f.search.id === id);
    next.push(...nextUp(mine.flatMap(f => f.stages), today).map(d => ({ field: `${id}:${d.category || mine[0].search.name}`, search: mine[0].search, d })));
  }
  return { fields: out, next, concept };
}
