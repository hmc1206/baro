// NotebookLM 자료: 노트 검색에서 ⌘J로 노트를 여러 개 담고, ⌘K에서
//  ① 소스 묶음 .md 만들기(클립보드 복사 + Finder 표시 + NotebookLM 열기)
//  ② NotebookLM 결과 저장(복사해 온 글 → .md)  ③ Baro AI로 학습 자료 만들기(답변 화면 → ⌘S 저장)
// 저장은 Rust nlm.rs (Vault/00_Inbox/NotebookLM, 머리말·원본 링크 포함)
import { useState } from "react";
import { nlmPack, nlmSaveClipboard } from "./nlm";
import type { Action, Item, View } from "../commands";
import type { Doc } from "../notes";
import type { Setter } from "./ctx";

export type Picked = { file: string; name: string };

export function useNlm({ setView, askGuide }: { setView: Setter<View | null>; askGuide: (files: string[], topic: string) => void }) {
  const [picked, setPicked] = useState<Picked[]>([]);
  const has = (file: string) => picked.some(p => p.file === file);
  const toggle = (d: Doc) => setPicked(ps => ps.some(p => p.file === d.file) ? ps.filter(p => p.file !== d.file) : [...ps, { file: d.file, name: d.name }]);
  const files = () => picked.map(p => p.file);
  const show = (title: string, text: string, error = false) => setView({ kind: "text", title, text, error });

  // ① 소스 묶음 ② NotebookLM 결과 저장 (동작은 nlm.ts, 여기선 결과 안내만)
  const pack = async (topic: string) => {
    const path = await nlmPack(files(), topic);
    show("NotebookLM 소스 묶음을 만들었어요", `노트 ${picked.length}개 → ${path}\n\n` +
      "NotebookLM에서 새 노트북 → 소스 추가 → 이 파일을 끌어 넣거나, '복사한 텍스트'로 붙여 넣으세요 (글은 클립보드에 복사돼 있어요).\n" +
      "NotebookLM이 만든 요약·학습 가이드를 복사한 뒤, 다시 ⌘K → 'NotebookLM 결과 저장'을 고르면 .md로 저장돼요.");
  };
  const saveResult = async (topic: string) => {
    const path = await nlmSaveClipboard(files(), topic);
    show("NotebookLM 결과를 저장했어요", `${path}\n\n원본 노트 ${picked.length}개가 링크로 붙어 있어요. 고른 노트는 그대로 두었어요 (⌘K → 고른 노트 비우기).`);
  };

  // 노트 항목에 붙일 동작: 담기/빼기(⌘J), 고른 게 있으면 자료 만들기 3가지 + 비우기
  const actions = (d: Doc, topic: string): Action[] => {
    const n = picked.length;
    const base: Action[] = [{ title: has(d.file) ? "NotebookLM 고른 노트에서 빼기" : "NotebookLM 자료용으로 담기", shortcut: "⌘J", keep: true, run: async () => toggle(d) }];
    if (!n) return base;
    return [...base,
      { title: `NotebookLM 소스 묶음 만들기 (${n}개)`, keep: true, run: () => pack(topic) },
      { title: `NotebookLM 결과 저장 (클립보드 → .md, ${n}개 출처)`, keep: true, run: () => saveResult(topic) },
      { title: `Baro AI로 학습 자료 만들기 (${n}개)`, keep: true, run: async () => askGuide(files(), topic) },
      { title: "NotebookLM 고른 노트 비우기", keep: true, run: async () => setPicked([]) },
    ];
  };
  // 목록에 ✓ 표시 + 동작 붙이기 (비밀번호 모음은 제외)
  const decorate = (it: Item, d: Doc, kind: string | undefined, topic: string): Item =>
    kind === "passwords" ? it : { ...it, title: has(d.file) ? `✓ ${it.title}` : it.title, actions: [...it.actions, ...actions(d, topic)] };

  return { picked, setPicked, decorate };
}
