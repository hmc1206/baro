// "실습 코드" 줄: 개념 노트에 연결한 코드 파일·폴더 열기, 앞부분 보기, 연결·빼기 (바탕화면 개념 노트와 런처 공부 카드가 같이 씀)
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { AttSearch, PickPreview, type Linked } from "../desktop/TodoFiles";
import { addPractice, practicePaths, removePractice } from "./practice";

const base = (p: string) => (p.replace(/\/+$/, "").split("/").pop() || p).normalize("NFC");

export function PracticeCode({ id, file }: { id: string; file: string }) {
  const [files, setFiles] = useState<Linked[]>([]);
  const [pick, setPick] = useState(false);
  const [open, setOpen] = useState<string | null>(null); // 앞부분을 보는 파일
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const cur = useRef(""); // 늦게 온 다른 노트의 결과를 버림
  const key = `${id}\n${file}`;
  const show = async (md: string) => {
    const paths = practicePaths(md);
    const st = paths.length ? await invoke<(object | null)[]>("file_stats", { paths }) : [];
    if (cur.current === key) setFiles(paths.map((path, i) => ({ path, exists: !!st[i] })));
  };
  useEffect(() => {
    cur.current = key;
    setFiles([]); setPick(false); setOpen(null); setErr("");
    invoke<string>("note_read", { id, file }).then(show).catch(e => { if (cur.current === key) setErr(String(e)); });
    return () => { cur.current = ""; };
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  // 노트를 새로 읽어 고친 뒤 저장. 그사이 Obsidian에서 바뀌었으면 note_write가 거절함
  const change = async (f: (md: string) => string) => {
    if (busy) return;
    setBusy(true); setErr("");
    try {
      const md = await invoke<string>("note_read", { id, file }), next = f(md);
      if (next !== md) { await invoke("note_write", { id, file, base: md, content: next, name: "" }); emit("notes-changed").catch(() => {}); }
      await show(next);
    } catch (e) { if (cur.current === key) setErr(String(e)); }
    setBusy(false);
  };
  const run = (cmd: "open_path" | "reveal", path: string) => invoke(cmd, { path }).catch(e => setErr(String(e)));
  // 파일 고르기 창의 키 입력이 런처 단축키로 넘어가지 않게 막음
  return <div className="pc" onKeyDown={e => { if (pick) e.stopPropagation(); }}>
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
