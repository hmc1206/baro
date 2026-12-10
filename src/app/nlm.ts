// NotebookLM 자료 만들기 공통 동작 (런처 노트 검색 useNlm · 바탕화면 노트 검색 패널이 같이 씀). 저장은 Rust nlm.rs
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const NLM_URL = "https://notebooklm.google.com/";
const obsidian = (path: string) => invoke("open_url", { url: `obsidian://open?path=${encodeURIComponent(path)}` }).catch(() => {});

// ① 소스 묶음 .md 저장 → 글 클립보드 복사 → Finder에서 파일 표시 → NotebookLM 열기. 저장한 경로
export async function nlmPack(files: string[], topic: string): Promise<string> {
  const r = await invoke<{ path: string; text: string }>("nlm_pack", { files, topic });
  await navigator.clipboard.writeText(r.text).catch(() => {});
  invoke("reveal", { path: r.path }).catch(() => {});
  invoke("open_url", { url: NLM_URL }).catch(() => {});
  return r.path;
}

// ② NotebookLM에서 복사해 온 글(클립보드)을 .md로 저장하고 Obsidian에서 열기. 저장한 경로
export async function nlmSaveClipboard(files: string[], topic: string): Promise<string> {
  const text = (await invoke<string>("clipboard_text").catch(() => "")).trim();
  const path = await invoke<string>("nlm_save", { files, topic, text, label: "NotebookLM자료" });
  obsidian(path);
  return path;
}

// ③ Baro AI로 학습 자료를 끝까지 받아 바로 .md로 저장하고 Obsidian에서 열기 (화면 없이: 바탕화면 패널용). 저장한 경로
// 답 조각(ai-chunk)은 모든 창에 가므로 다른 창과 겹치지 않는 큰 번호를 씀
let seq = 1_500_000_000;
export async function nlmGuideSave(files: string[], topic: string, onProgress: (chars: number) => void): Promise<string> {
  const id = ++seq;
  let text = "";
  let finish: (err: string | null) => void = () => {};
  const done = new Promise<string | null>(r => { finish = r; });
  const un = await Promise.all([
    listen<{ id: number; text: string }>("ai-chunk", e => { if (e.payload.id === id) { text += e.payload.text; onProgress(text.length); } }),
    listen<{ id: number; error: string | null }>("ai-done", e => { if (e.payload.id === id) finish(e.payload.error); }),
  ]);
  try {
    await invoke("nlm_guide", { id, files, topic });
    const err = await done;
    if (err) throw new Error(err);
    const path = await invoke<string>("nlm_save", { files, topic, text, label: "AI정리" });
    obsidian(path);
    return path;
  } finally { un.forEach(f => f()); }
}
