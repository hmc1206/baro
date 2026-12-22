// 할 일에 연결한 로컬 파일: 경로만 이 Mac(todo-files.json)에 기억하고, 파일 찾기와 같은 검색으로 고름
import { memo, useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { createPortal } from "react-dom";
import { fileKind, fmtSize, shortDir } from "../app/filekinds";
import type { FilePrev } from "../app/views";
import type { CalEvent } from "../app/calendar";

export type Linked = { path: string; exists: boolean };
const nfc = (p: string) => p.normalize("NFC");
const base = (p: string) => nfc(p).split("/").pop() ?? p;

const CHANGED = "todo-files-changed";
const notify = () => { window.dispatchEvent(new Event(CHANGED)); };

// 보이는 할 일들의 연결 파일을 불러오고, 추가·삭제는 먼저 화면에 반영한 뒤 저장 (실패하면 다시 불러옴)
export function useTodoFiles(events: CalEvent[]) {
  const [map, setMap] = useState<Record<string, Linked[]>>({});
  const key = events.map(e => e.id).join("\n");
  const reload = useCallback(() => {
    const ids = key ? key.split("\n") : [];
    if (!ids.length) { setMap({}); return; }
    invoke<Record<string, Linked[]>>("todo_files", { ids }).then(setMap).catch(() => setMap({}));
  }, [key]);
  useEffect(reload, [reload]);
  // 홈과 할 일 화면이 각자 이 훅을 쓰므로, 저장이 끝나면 알려서 다른 쪽도 다시 불러오게 함
  useEffect(() => { window.addEventListener(CHANGED, reload); return () => window.removeEventListener(CHANGED, reload); }, [reload]);
  const add = (id: string, path: string) => {
    setMap(m => (m[id] ?? []).some(f => f.path === path) ? m : { ...m, [id]: [...(m[id] ?? []), { path, exists: true }] });
    invoke("todo_file_add", { id, path }).then(notify, reload);
  };
  const remove = (id: string, path: string) => {
    setMap(m => { const v = (m[id] ?? []).filter(f => f.path !== path); const n = { ...m }; if (v.length) n[id] = v; else delete n[id]; return n; });
    invoke("todo_file_remove", { id, path }).then(notify, reload);
  };
  return { map, add, remove };
}

// 칩 목록: 누르면 열기, ✕로 연결 해제 (onRemove가 없으면 읽기 전용)
export function AttChips({ files, onRemove, onMsg }: { files: Linked[]; onRemove?: (path: string) => void; onMsg?: (m: string) => void }) {
  return <>{files.map(f => (
    <span key={f.path} className={`dk-att-chip${f.exists ? "" : " gone"}`} title={f.exists ? nfc(f.path) : "파일을 찾을 수 없어요"}>
      <button className="dk-att-open" disabled={!f.exists} title={f.exists ? `${nfc(f.path)}\n(${shortDir(nfc(f.path))})` : "파일을 찾을 수 없어요"}
        onClick={e => { e.stopPropagation(); invoke("open_path", { path: f.path }).catch(err => onMsg?.(String(err))); }}>
        <span aria-hidden>📄</span><span className="dk-att-name">{base(f.path)}</span>
      </button>
      {onRemove && <button className="dk-att-x" title="연결 해제" onClick={e => { e.stopPropagation(); onRemove(f.path); }}>✕</button>}
    </span>
  ))}</>;
}

// 연결할 파일 고르기: 큰 팝업 (왼쪽 결과 목록 + 오른쪽 미리보기). 파일 찾기와 같은 검색 (비우면 최근 파일)
// Enter/클릭으로 연결, ↑↓로 이동, Esc로 닫기
type Stat = { size: number; modified: number } | null;
const ago = (sec: number) => {
  const d = Math.floor((Date.now() / 1000 - sec) / 86400);
  return d <= 0 ? "오늘" : d < 31 ? `${d}일 전` : d < 365 ? `${Math.floor(d / 30)}개월 전` : `${Math.floor(d / 365)}년 전`;
};
const ext = (p: string) => { const n = base(p); const i = n.lastIndexOf("."); return i > 0 ? n.slice(i + 1).toUpperCase().slice(0, 4) : "·"; };
const cut = (t: string) => { const l = t.split("\n"); const s = l.slice(0, 60).join("\n"); return s.length > 4000 || l.length > 60 ? s.slice(0, 4000) + "\n…" : s; };

export function PickPreview({ path }: { path?: string }) {
  const [st, setSt] = useState<{ path: string; prev: FilePrev | null } | null>(null);
  // 큰 문서는 썸네일을 만드는 데 몇 초 걸려서, 한 번에 하나만 만들고 끝나면 그때 고른 파일로 넘어감
  const want = useRef<string | undefined>(undefined), busy = useRef(false);
  useEffect(() => {
    want.current = path;
    if (!path) return;
    const load = async () => {
      if (busy.current) return;
      busy.current = true;
      for (let p = want.current, done = ""; p && p !== done; p = want.current) {
        const prev = await invoke<FilePrev>("file_preview", { path: p }).catch(() => null);
        if (want.current === p) setSt({ path: p, prev });
        done = p;
      }
      busy.current = false;
    };
    const t = setTimeout(load, 200);
    return () => { clearTimeout(t); want.current = undefined; };
  }, [path]);
  if (!path) return <div className="dk-pick-prev"><p className="dk-pick-hint">파일을 고르면 내용이 여기에 보여요</p></div>;
  const loading = st?.path !== path;
  const p = loading ? null : st.prev;
  const open = () => invoke("open_path", { path }).catch(() => {});
  return (
    <div className="dk-pick-prev">
      {loading ? <div className="dk-pick-skel"><i /><i /><i /><i /></div>
      : p?.kind === "image" && p.image ? <img className="dk-pick-thumb" src={p.image} alt="" />
      : p?.kind === "text" && p.text.trim() ? <pre className="dk-pick-text">{cut(p.text)}</pre>
      : p?.kind === "dir" ? <pre className="dk-pick-text">{p.text.split("\n").slice(0, 30).join("\n") || "(빈 폴더)"}</pre>
      : <div className="dk-pick-hint"><p>미리 볼 수 없어요</p><button className="dk-att-add" onClick={open}>열기</button></div>}
    </div>
  );
}

// 결과 한 줄. 바뀐 줄만 다시 그림
const PickRow = memo(function PickRow({ p, i, on, has, s, onMove, onPick }: { p: string; i: number; on: boolean; has: boolean; s?: Stat; onMove: (i: number, e: React.MouseEvent) => void; onPick: (p: string) => void }) {
  return (
    <li className={`${on ? "on" : ""}${has ? " has" : ""}`} onMouseMove={e => onMove(i, e)} onClick={() => onPick(p)} title={nfc(p)}>
      <span className="dk-pick-ext">{ext(p)}</span>
      <span className="dk-pick-main">
        <span className="dk-att-name">{base(p)}</span>
        <small>{shortDir(nfc(p))}</small>
      </span>
      <span className="dk-pick-side">{has ? <b>연결됨</b> : s ? <>{ago(s.modified)}<br />{fmtSize(s.size)}</> : null}</span>
    </li>
  );
});

// code: 검색어가 없을 때 최근 코드 파일만 (실습 코드 연결)
export function AttSearch({ onPick, onClose, linked, code }: { onPick: (path: string) => void; onClose: () => void; linked: string[]; code?: boolean }) {
  const [q, setQ] = useState("");
  const [paths, setPaths] = useState<string[]>([]);
  const [stats, setStats] = useState<Record<string, Stat>>({});
  const [sel, setSel] = useState(0);
  const [loading, setLoading] = useState(false);
  const box = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => box.current?.focus(), []);
  useEffect(() => {
    let live = true;
    const t = setTimeout(() => {
      setLoading(true);
      invoke<string[]>(q.trim() ? "files_wide" : "files_recent", q.trim() ? { q: q.trim() } : {})
        .then(p => {
          if (!live) return;
          const top = (code && !q.trim() ? p.filter(x => fileKind(x) === "코드") : p).slice(0, 60);
          setPaths(top); setSel(0);
          invoke<Stat[]>("file_stats", { paths: top }).then(r => { if (live) setStats(Object.fromEntries(top.map((x, i) => [x, r[i]]))); }).catch(() => {});
        }).catch(() => {}).finally(() => live && setLoading(false));
    }, q.trim() ? 220 : 0);
    return () => { live = false; clearTimeout(t); };
  }, [q, code]);
  useEffect(() => { list.current?.scrollTo(0, 0); }, [paths]);
  // ↑↓로 옮길 때만 그 줄이 보이게 스크롤 (마우스로 스크롤할 때 목록을 끌어당기지 않게)
  const byKey = useRef(false);
  useEffect(() => {
    if (byKey.current) list.current?.children[sel]?.scrollIntoView({ block: "nearest" });
    byKey.current = false;
  }, [sel]);
  // 스크롤로 줄이 마우스 밑을 지나가는 것은 무시하고, 마우스를 실제로 움직였을 때만 고름
  const at = useRef("");
  const onMove = useCallback((i: number, e: React.MouseEvent) => {
    const now = `${e.screenX},${e.screenY}`;
    if (at.current && at.current !== now) { byKey.current = false; setSel(i); }
    at.current = now;
  }, []);
  const pick = (p: string) => { onPick(p); onClose(); };
  const pickRef = useRef(pick);
  pickRef.current = pick;
  const onRow = useCallback((p: string) => pickRef.current(p), []);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") { e.stopPropagation(); onClose(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); byKey.current = true; setSel(s => Math.min(s + 1, paths.length - 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); byKey.current = true; setSel(s => Math.max(s - 1, 0)); }
    else if (e.key === "Enter" && paths[sel] && !e.nativeEvent.isComposing) { e.preventDefault(); pick(paths[sel]); }
  };
  return createPortal(
    <div className="dk-pick-back" onMouseDown={onClose}>
      <div className="dk-pick dk-glass" role="dialog" aria-label="연결할 파일 고르기" onKeyDown={key} onMouseDown={e => e.stopPropagation()}>
        <input ref={box} className="dk-pin dk-pick-q" value={q} placeholder={`연결할 ${code ? "파일·폴더 이름 (비우면 최근 코드)" : "파일 이름 (비우면 최근 파일)"} · ↑↓ 이동 · Enter 연결 · Esc 닫기`} onChange={e => setQ(e.target.value)} />
        <div className="dk-pick-body">
          <ul className="dk-pick-res" ref={list}>
            {paths.map((p, i) => <PickRow key={p} p={p} i={i} on={i === sel} has={linked.includes(p)} s={stats[p]} onMove={onMove} onPick={onRow} />)}
            {!paths.length && <li className="dk-pick-none">{loading ? "찾는 중…" : q.trim() ? "찾는 파일이 없어요" : "최근 파일이 없어요"}</li>}
          </ul>
          <PickPreview path={paths[sel]} />
        </div>
      </div>
    </div>, document.body);
}
