// 바탕화면 "커리큘럼" 화면
// 왼쪽 = 분야별 진행. 분야를 누르면 그 아래로 단계 목록이 펼쳐지고, 단계를 누르면 개념까지
// 오른쪽 = 고른 분야의 다음 할 일·복습할 개념. 개념을 누르면 아래 카드가 그 개념 내용으로 바뀌고, "공부 카드"로 런처의 공부 카드를 엶
// 런처 커리큘럼과 같은 데이터(loadDocs·nextUp·conceptDocs)를 읽음
import { useEffect, useMemo, useState } from "react";
import { marked } from "marked";
import { invoke } from "@tauri-apps/api/core";
import { getConfig, loadConfig } from "../commands";
import { byStage, conceptDocs, conceptsOf, hubWarnings, loadDocs, localDate, nextUp, reviewGap, addDays, type Concept, type Doc, type NoteSearch } from "../notes";
import { renderMarks, wikiNames } from "../app/highlight";
import { useHighlighter } from "../app/useHighlighter";
import { hidePractice } from "../app/practice";
import { PracticeCode } from "../app/PracticeCode";
import { applyConcept, fieldProgress, isDoing, isDone, type Field, type Next } from "./curriculumData";

export { fieldProgress };
const STATES = ["학습 전", "학습 중", "복습 필요", "완료"];

// 아래 카드에 보여 줄 개념: 어느 커리큘럼·단계의 어느 개념인지 + 읽어 온 개념 노트
type Focus = { search: NoteSearch; stage: Doc; c: Concept; doc?: Doc; loading: boolean; error?: string };
type Data = { fields: Field[]; next: Next[]; loaded: boolean; error: string | null; fresh?: boolean; warn?: string[] }; // fresh: 이번에 새로 읽은 것 (아니면 지난번 결과)

// 지난번 결과를 저장해 두고 화면을 열면 먼저 보여 줌 (외장 디스크 첫 읽기가 15~30초라서). 단계의 reviews는 Map이라 따로 변환
const SNAP_KEY = "baro.desktop.study.snap";
const toJson = (_: string, v: unknown) => v instanceof Map ? { __map: [...v] } : v;
const fromJson = (_: string, v: unknown) => v && typeof v === "object" && "__map" in v ? new Map((v as { __map: [unknown, unknown][] }).__map) : v;
function readSnap(): Data | null {
  try {
    const raw = localStorage.getItem(SNAP_KEY);
    const d = raw ? JSON.parse(raw, fromJson) as Data : null;
    return d && Array.isArray(d.fields) && Array.isArray(d.next) ? { ...d, loaded: true, error: null, fresh: false } : null;
  } catch { return null; }
}
function saveSnap(d: Data) {
  try { localStorage.setItem(SNAP_KEY, JSON.stringify({ fields: d.fields, next: d.next }, toJson)); } catch { /* 저장 못 해도 화면은 그대로 */ }
}

const PICK_KEY = "baro.desktop.study.field";
async function load(): Promise<Omit<Data, "loaded">> {
  // 바탕화면 창은 런처와 따로라 설정을 직접 읽음
  const cfg = getConfig().note_searches.length ? getConfig() : await loadConfig();
  const searches = cfg.note_searches.filter(s => s.kind === "curriculum");
  if (!searches.length) return { fields: [], next: [], error: "config.json에 커리큘럼(kind: curriculum) 노트 검색이 없어요" };
  const fields: Field[] = [], next: Next[] = [], errs: string[] = [], warn: string[] = [];
  for (const search of searches) {
    try {
      const docs = await loadDocs(search);
      const byField = new Map<string, Doc[]>();
      for (const d of docs) byField.set(d.category || search.name, [...byField.get(d.category || search.name) ?? [], d]);
      for (const [name, stages] of byField)
        fields.push({ key: `${search.id}:${name}`, search, name, stages: [...stages].sort(byStage), hub: stages[0].file, ...fieldProgress(stages) });
      next.push(...nextUp(docs).map(d => ({ field: `${search.id}:${d.category || search.name}`, search, d })));
      warn.push(...hubWarnings.get(search.id) ?? []);
    } catch (e) { errs.push(`${search.name}: ${e}`); }
  }
  return { fields, next, error: errs.length ? errs.join("\n") : null, warn };
}

// onReload: "새로 읽기" 버튼을 누르면 바탕 그래프도 다시 읽게 (창이 다시 보일 때는 커리큘럼만)
export function CurriculumBoard({ onReload }: { onReload?: () => void }) {
  const [data, setData] = useState<Data>(() => readSnap() ?? { fields: [], next: [], loaded: false, error: null });
  const [busy, setBusy] = useState(false);
  const [pick, setPick] = useState<string | null>(() => { try { return localStorage.getItem(PICK_KEY); } catch { return null; } });
  const [openStage, setOpenStage] = useState<string | null>(null);
  const [focus, setFocus] = useState<Focus | null>(null);
  const [edit, setEdit] = useState<{ busy: boolean; err?: string }>({ busy: false }); // 상태·복습 저장 중/실패
  // 개념 노트 읽기 (단계의 개념 노트를 한 번에 읽고 그중 이 개념)
  const show = (search: NoteSearch, stage: Doc, c: Concept) => {
    const same = (x: Concept) => x.hubFile === c.hubFile && x.hubIndex === c.hubIndex && x.name === c.name;
    setFocus({ search, stage, c, loading: true }); setEdit({ busy: false });
    conceptDocs(search, stage)
      .then(ds => setFocus(f => f && same(f.c) ? { ...f, loading: false, doc: ds.find(d => d.concept && same(d.concept)) } : f))
      .catch(e => setFocus(f => f && same(f.c) ? { ...f, loading: false, error: String(e) } : f));
  };
  // 런처에서 그 개념의 공부 카드 열기
  const card = (x: Focus) => invoke("open_launcher", { action: `concept:${JSON.stringify({ id: x.search.id, file: x.stage.file, heading: x.stage.heading ?? "", name: x.c.name })}` });
  // 상태·복습 기록: 런처와 같은 명령으로 노트를 고치고(허브 줄 note_task_state, 머리말 last_studied·next_review는 note_set_field),
  // 성공하면 메모리의 데이터만 다시 계산해 화면·저장해 둔 결과에 반영 (15~30초 전체 읽기는 안 함)
  const save = async (x: Focus, p: { status?: string; review?: string }, today: string) => {
    const id = x.search.id, c = x.c;
    setEdit({ busy: true });
    try {
      if (p.review && x.doc?.file) await invoke("note_set_field", { id, file: x.doc.file, key: "next_review", value: p.review });
      if (p.status) await invoke("note_task_state", { id, file: c.hubFile, index: c.hubIndex, text: c.hubText, value: p.status });
      const stamp = p.status !== "학습 전" && !!x.doc?.file;
      if (stamp) await invoke("note_set_field", { id, file: x.doc!.file, key: "last_studied", value: today }).catch(() => {});
      const r = applyConcept(data.fields, c, p);
      const nd = { ...data, fields: r.fields, next: r.next };
      setData(nd); saveSnap(nd);
      const stage = r.fields.flatMap(f => f.stages).find(st => st.file === c.hubFile && conceptsOf(st).some(k => k.hubIndex === c.hubIndex));
      setFocus(f => f && f.c.hubFile === c.hubFile && f.c.hubIndex === c.hubIndex ? { ...f, c: r.concept ?? f.c, stage: stage ?? f.stage,
        doc: f.doc && { ...f.doc, meta: { ...f.doc.meta, ...(stamp ? { last: today } : {}), ...(p.review ? { review: p.review } : {}) } } } : f);
      setEdit({ busy: false });
    } catch (e) { setEdit({ busy: false, err: String(e) }); }
  };
  const setState = (x: Focus, value: string) => { if (value !== x.c.status) save(x, { status: value }, localDate()); };
  const reviewed = (x: Focus) => {
    const today = localDate(), last = x.doc?.meta.last;
    save(x, { review: addDays(today, reviewGap(x.c.review ?? x.doc?.meta.review, last)), ...(x.c.status === "복습 필요" ? { status: "완료" } : {}) }, today);
  };
  const focusHtml = useMemo(() => {
    const d = focus?.doc;
    if (!d) return "";
    const md = hidePractice(d.body || "").replace(/<!--[\s\S]*?-->/g, "").trim();
    return marked.parse(wikiNames(renderMarks(md)) || (d.stub ? "_아직 개념 노트가 없어요. 공부 카드에서 만들 수 있어요_" : "_내용이 없는 노트예요_"), { async: false }) as string;
  }, [focus]);
  // 형광펜: 노트 원문에 ==글== 로 저장하고, 화면의 본문에도 같은 변경 (못 하면 노트를 다시 읽음)
  const hl = useHighlighter(focus?.doc?.file ? { id: focus.search.id, file: focus.doc.file } : null, op => {
    const x = focus;
    if (!x?.doc) return;
    const b = op(x.doc.body || "");
    if ("md" in b) setFocus(f => f && f.doc === x.doc ? { ...f, doc: { ...x.doc!, body: b.md } } : f);
    else show(x.search, x.stage, x.c);
  });
  useEffect(() => hl.clear(), [focus?.doc]); // eslint-disable-line react-hooks/exhaustive-deps
  const reload = () => {
    setBusy(true);
    return load().then(d => {
      const next = { ...d, loaded: true, fresh: true };
      setData(next);
      if (!d.error && d.fields.length) saveSnap(next);
    }, e => setData(x => ({ ...x, loaded: true, error: String(e) }))).finally(() => setBusy(false));
  };
  useEffect(() => {
    reload();
    // 런처에서 공부하고 돌아오면 새로 (창이 다시 보일 때)
    const on = () => { if (document.visibilityState === "visible") reload(); };
    document.addEventListener("visibilitychange", on);
    window.addEventListener("focus", on);
    return () => { document.removeEventListener("visibilitychange", on); window.removeEventListener("focus", on); };
  }, []);
  // 고른 분야가 없거나 사라졌으면 첫 분야
  const field = data.fields.find(f => f.key === pick) ?? data.fields[0];
  const choose = (key: string) => {
    setPick(key); setOpenStage(null); setFocus(null);
    try { localStorage.setItem(PICK_KEY, key); } catch { /* 기억 못 해도 고르기는 됨 */ }
  };
  const study = (s: NoteSearch) => invoke("open_launcher", { action: `note:${s.id}` });
  const obsidian = (file: string) => invoke("open_url", { url: `obsidian://open?path=${encodeURIComponent(file)}` });
  const mine = data.next.filter(x => x.field === field?.key);
  const todo = mine.filter(x => x.d.next?.section === "다음 할 일");
  const review = mine.filter(x => x.d.next?.section !== "다음 할 일");
  const empty = (msg: string) => <p className="dk-cu-none">{data.loaded ? msg : "불러오는 중…"}</p>;
  const chip = (s?: string) => <span className={`dk-cu-chip${isDone(s) ? " done" : isDoing(s) ? " doing" : s === "복습 필요" || s === "review" ? " review" : ""}`}>{s || "학습 전"}</span>;

  // 오른쪽 카드 한 줄: 개념 + 단계 + 이유. 누르면 런처 공부 카드
  const row = ({ search, d }: Next) => {
    const c = d.next!.concept;
    return (
      <li key={`${c.hubFile}#${c.hubIndex}#${c.name}`} className={focus && focus.c.hubFile === c.hubFile && focus.c.hubIndex === c.hubIndex ? "on" : ""}
        onClick={() => show(search, d, c)} title="개념 내용 보기">
        <span className="dk-lt">{c.name}<small className="dk-cu-sub">{d.heading ?? d.name}</small></span>
        <span className="dk-lm">{d.next!.why}</span>
      </li>
    );
  };

  // 왼쪽에서 펼친 분야의 단계 목록 (단계를 누르면 개념까지)
  const stages = (f: Field) => (
    <ul className="dk-cu-stages">
      {f.stages.map(st => {
        const id = `${st.file}#${st.heading ?? ""}`;
        const cs = conceptsOf(st).filter(c => c.hubIndex >= 0);
        const done = cs.filter(c => isDone(c.status)).length;
        const open = openStage === id;
        return (
          <li key={id} className={open ? "on" : ""}>
            <div className="dk-cu-stage" onClick={e => { e.stopPropagation(); setOpenStage(open ? null : id); }}>
              <span className="dk-cu-name">{st.heading ?? st.name}</span>
              {cs.length > 0 && <em>{done}/{cs.length}</em>}
              {chip(st.meta.status)}
            </div>
            {open && (cs.length ? <ul className="dk-cu-concepts">
              {cs.map(c => (
                <li key={`${c.hubIndex}:${c.name}`} className={focus && focus.c.hubFile === c.hubFile && focus.c.hubIndex === c.hubIndex ? "on" : ""}
                  onClick={e => { e.stopPropagation(); show(f.search, st, c); }} title="개념 내용 보기">
                  <span className="dk-cu-name">{c.name}</span>
                  {chip(c.status)}
                </li>
              ))}
            </ul> : <p className="dk-cu-none">개념 목록이 없는 단계예요 · <button className="dk-link" onClick={e => { e.stopPropagation(); obsidian(st.file); }}>Obsidian에서 보기</button></p>)}
          </li>
        );
      })}
    </ul>
  );

  return (
    <main className="dk-board dk-cu">
      <section className="dk-glass dk-cu-fields">
        <div className="dk-box-k"><b>분야별 진행</b><span>누르면 단계가 펼쳐져요</span><button className="dk-link" disabled={busy} onClick={() => { onReload?.(); reload(); }}>{busy ? (data.fields.length ? "새로 읽는 중…" : "불러오는 중…") : "새로 읽기"}</button></div>
        {data.fields.length ? <ul className="dk-cu-list">
          {data.fields.map(f => {
            const pct = f.total ? Math.round(f.done / f.total * 100) : 0;
            const on = f.key === field?.key;
            return (
              <li key={f.key} className={on ? "on" : ""} onClick={() => choose(f.key)}>
                <div className="dk-cu-head">
                  <b>{f.name}</b>
                  <em>{f.done}/{f.total} {f.unit} · {pct}%</em>
                </div>
                <div className="dk-cu-bar"><i style={{ width: `${pct}%` }} /></div>
                <div className="dk-cu-foot">
                  <span>지금: {f.stage || "—"}</span>
                  <button className="dk-link" onClick={e => { e.stopPropagation(); study(f.search); }}>공부하기</button>
                  <button className="dk-link" onClick={e => { e.stopPropagation(); obsidian(f.hub); }}>Obsidian</button>
                </div>
                {on && stages(f)}
              </li>
            );
          })}
        </ul> : empty("커리큘럼이 없어요")}
        {data.error && <p className="dk-cu-err">{data.error}</p>}
        {data.warn?.length ? <ul className="dk-cu-warn" title="커리큘럼/90_템플릿/허브 템플릿 형식을 참고하세요">{data.warn.map(w => <li key={w}>{w}</li>)}</ul> : null}
      </section>
      <div className="dk-cu-side">
        <section className="dk-glass">
          <div className="dk-box-k"><b>다음 할 일</b><span>{field?.name ?? ""}</span><em>{todo.length}</em></div>
          {todo.length ? <ul className="dk-rows">{todo.map(row)}</ul> : empty("이어서 할 개념이 없어요")}
        </section>
        {focus ? <section className="dk-glass dk-cu-focus">
          <div className="dk-box-k">
            <b>{focus.c.name}</b>{chip(focus.c.status)}
            <button className="dk-x" onClick={() => setFocus(null)} title="복습할 개념으로 돌아가기">✕</button>
          </div>
          <small className="dk-cu-sub">{focus.stage.heading ?? focus.stage.name}{focus.c.review ? ` · 복습일 ${focus.c.review}` : ""}{focus.c.prereq && focus.c.prereq !== "없음" ? ` · 선행 ${focus.c.prereq}` : ""}</small>
          {focus.c.desc && <p className="dk-cu-desc">{focus.c.desc}</p>}
          {focus.loading ? empty("") : focus.error ? <p className="dk-cu-err">{focus.error}</p>
            : <article className="md dk-cu-md" onMouseUp={hl.onMouseUp} onScroll={hl.clear} dangerouslySetInnerHTML={{ __html: focusHtml }} />}
          {hl.button}
          {focus.doc?.file && <PracticeCode id={focus.search.id} file={focus.doc.file} title={focus.doc.name} />}
          {focus.c.hubIndex >= 0 && <div className="dk-cu-state" role="group" aria-label="학습 상태">
            {STATES.map(v => <button key={v} className={focus.c.status === v ? "on" : ""} disabled={edit.busy} onClick={() => setState(focus, v)}>{v}</button>)}
            {focus.doc?.file && (focus.c.status === "복습 필요" || (focus.c.status === "완료" && !!focus.c.review && focus.c.review <= localDate())) &&
              <button className="dk-btn" disabled={edit.busy} onClick={() => reviewed(focus)}>복습했어요</button>}
            {edit.busy && <small>저장 중…</small>}
          </div>}
          {edit.err && <p className="dk-cu-err">{edit.err}</p>}
          <div className="dk-cu-acts">
            <button className="dk-btn primary" onClick={() => card(focus)}>공부 카드</button>
            {focus.doc?.file && <button className="dk-btn" onClick={() => obsidian(focus.doc!.file)}>Obsidian에서 열기</button>}
          </div>
        </section> : <section className="dk-glass">
          <div className="dk-box-k"><b>복습할 개념</b><span>{field?.name ?? ""}</span><em>{review.length}</em></div>
          {review.length ? <ul className="dk-rows">{review.map(row)}</ul> : empty("오늘 복습할 개념이 없어요")}
        </section>}
      </div>
    </main>
  );
}
