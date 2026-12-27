// 개념 노트 아래 줄 (바탕화면 개념 노트와 런처 공부 카드가 같이 씀)
// "내 노트": 파트별 공부 노트 열기 · "실습 코드": 연결한 코드 파일·폴더 열기, 앞부분 보기, 연결·빼기
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { AttSearch, PickPreview, type Linked } from "../desktop/TodoFiles";
import type { StudyPart } from "./types";
import { now } from "./memo";
import { addPractice, practicePaths, removePractice } from "./practice";

const base = (p: string) => (p.replace(/\/+$/, "").split("/").pop() || p).normalize("NFC");

const PART = "실습 코드";

export function PracticeCode({ id, file, title }: { id: string; file: string; title: string }) {
  const [mine, setMine] = useState<StudyPart[]>([]);
  const [files, setFiles] = useState<Linked[]>([]);
  const [pick, setPick] = useState(false);
  const [open, setOpen] = useState<string | null>(null); // 앞부분을 보는 파일
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const cur = useRef(""); // 늦게 온 다른 노트의 결과를 버림
  const key = `${id}\n${file}`;
  const load = async () => {
    const parts = await invoke<StudyPart[]>("study_list", { file });
    if (cur.current === key) setMine(parts);
    const paths = practicePaths(parts.find(p => p.part === PART)?.body ?? "");
    const st = paths.length ? await invoke<(object | null)[]>("file_stats", { paths }) : [];
    if (cur.current === key) setFiles(paths.map((path, i) => ({ path, exists: !!st[i] })));
  };
  useEffect(() => {
    cur.current = key;
    setFiles([]); setMine([]); setPick(false); setOpen(null); setErr("");
    const again = () => { load().catch(e => { if (cur.current === key) setErr(String(e)); }); };
    again();
    window.addEventListener("focus", again); // 메모 화면이나 Obsidian에서 적고 돌아왔을 때
    return () => { cur.current = ""; window.removeEventListener("focus", again); };
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  // 노트를 새로 읽어 고친 뒤 저장. 그사이 Obsidian에서 바뀌었으면 note_write가 거절함
  const change = async (f: (md: string) => string) => {
    if (busy) return;
    setBusy(true); setErr("");
    try {
      const note = await invoke<string>("study_ensure", { file, title, part: PART, date: now().date });
      const md = await invoke<string>("note_read", { id, file: note }), next = f(md);
      if (next !== md) { await invoke("note_write", { id, file: note, base: md, content: next, name: "" }); emit("notes-changed").catch(() => {}); }
      await load();
    } catch (e) { if (cur.current === key) setErr(String(e)); }
    setBusy(false);
  };
  const run = (cmd: "open_path" | "reveal", path: string) => invoke(cmd, { path }).catch(e => setErr(String(e)));
  // 파일 고르기 창의 키 입력이 런처 단축키로 넘어가지 않게 막음
  return <div className="pc" onKeyDown={e => { if (pick) e.stopPropagation(); }}>
    {mine.length > 0 && <div className="pc-row">
      <b>내 노트</b>
      {mine.map(p => <button key={p.file} className="dk-att-add" title="Obsidian에서 열기"
        onClick={() => invoke("open_url", { url: `obsidian://open?path=${encodeURIComponent(p.file)}` }).catch(e => setErr(String(e)))}>{p.part}</button>)}
    </div>}
    <div className="pc-row">
      <b>실습 코드</b>
      {files.map(f => <span key={f.path} className={`dk-att-chip${f.exists ? "" : " gone"}`} title={f.exists ? f.path.normalize("NFC") : `파일 없음: ${f.path.normalize("NFC")}`}>
        <button className="dk-att-open" disabled={!f.exists} onClick={() => run("open_path", f.path)}><span className="dk-att-name">{base(f.path)}</span></button>
        {f.exists ? <>
          <button className="dk-att-x" aria-pressed={open === f.path} onClick={() => setOpen(o => o === f.path ? null : f.path)}>{open === f.path ? "접기" : "보기"}</button>
          <button className="dk-att-x" title="Finder에서 보기" onClick={() => run("reveal", f.path)}>위치</button>
        </> : <small className="pc-gone">파일 없음</small>}
        <button className="dk-att-x" title="연결 빼기 (코드 파일은 그대로)" disabled={busy} onClick={() => { if (open === f.path) setOpen(null); change(md => removePractice(md, f.path)); }}>✕</button>
      </span>)}
      <button className="dk-att-add" disabled={busy} onClick={() => setPick(true)}>＋ 코드 연결</button>
    </div>
    {err && <p className="pc-err">{err}</p>}
    {open && <div className="pc-prev"><PickPreview path={open} /></div>}
    {pick && <AttSearch code linked={files.map(f => f.path)} onPick={p => change(md => addPractice(md, p))} onClose={() => setPick(false)} />}
  </div>;
}
