// 할 일 세부사항: 노션 페이지 본문을 글로 보여 주고 고침 (글로 되돌릴 수 있는 블록만 고칠 수 있음)
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CalEvent } from "../app/calendar";

type PageText = { text: string; editable: boolean };
const cache = new Map<string, PageText>(); // 이번 실행 동안 할 일마다 한 번만 읽기

export function TodoDetail({ ev, onOpen }: { ev: CalEvent; onOpen: () => void }) {
  const [data, setData] = useState<PageText | null>(cache.get(ev.id) ?? null);
  const [err, setErr] = useState<string | null>(null);
  const [draft, setDraft] = useState<string | null>(null); // null이면 보기, 글이면 고치는 중
  const [saving, setSaving] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    setDraft(null); setErr(null); setSaving(false);
    const hit = cache.get(ev.id);
    setData(hit ?? null);
    if (hit) return;
    let live = true;
    invoke<PageText>("notion_page_text", { account: ev.account, page: ev.id })
      .then(d => { cache.set(ev.id, d); if (live) setData(d); })
      .catch(e => { if (live) setErr(String(e).replace(/^Error: /, "")); });
    return () => { live = false; };
  }, [ev.id]);
  useEffect(() => { const a = area.current; if (a) { a.style.height = "auto"; a.style.height = `${a.scrollHeight}px`; } }, [draft]);
  useEffect(() => { if (draft !== null) area.current?.focus(); }, [draft === null]);

  const save = async () => {
    if (draft === null || saving) return;
    setSaving(true); setErr(null);
    try {
      await invoke("notion_page_set_text", { account: ev.account, page: ev.id, text: draft });
      const next = { text: draft.replace(/\r/g, "").replace(/\n+$/, ""), editable: true };
      cache.set(ev.id, next); setData(next); setDraft(null);
    } catch (e) { setErr(String(e).replace(/^Error: /, "")); }
    setSaving(false);
  };
  // 글 입력 중 키는 바탕화면 전체 단축키(Esc 패널 닫기, ⌘1~3 화면 전환 등)로 새지 않게
  const keys = (e: React.KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Escape") { e.preventDefault(); if (!saving) setDraft(null); }
    else if (e.key === "Enter" && e.metaKey) { e.preventDefault(); save(); }
  };
  return (
    <div className="dk-detail-box">
      <div className="dk-detail-k"><b>세부사항</b>
        {data && draft === null && data.editable && <button className="dk-detail-btn" onClick={() => { setErr(null); setDraft(data.text); }}>{data.text ? "세부사항 고치기" : "세부사항 쓰기"}</button>}
      </div>
      {!data && !err && <span className="dk-skel sm" />}
      {draft !== null ? <>
        <textarea ref={area} className="dk-detail-ta" value={draft} disabled={saving} rows={3} placeholder="메모를 적어요 (⌘Enter 저장 · Esc 취소)"
          onChange={e => setDraft(e.target.value)} onKeyDown={keys} onKeyUp={e => e.stopPropagation()} />
        <div className="dk-detail-acts">
          <button className="dk-btn primary" disabled={saving} onClick={save}>{saving ? "저장 중…" : "저장"}</button>
          <button className="dk-link" disabled={saving} onClick={() => { setDraft(null); setErr(null); }}>취소</button>
        </div>
      </> : data && (data.text ? <pre className="dk-detail-txt">{data.text}</pre> : data.editable && <p className="dk-detail-empty">아직 적은 세부사항이 없어요</p>)}
      {data && !data.editable && draft === null && <p className="dk-detail-note">노션에서만 고칠 수 있는 내용이 있어요 · <button className="dk-link" onClick={onOpen}>노션에서 열기</button></p>}
      {err && <p className="dk-detail-err">{err}</p>}
    </div>
  );
}
