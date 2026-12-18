// 바탕화면 홈 '오늘의 단어': vocab.py가 고른 오늘 복습 단어를 하나씩 보여 주고 바로 채점 (계산·기록은 vocab.py, 기술 결정 25)
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Word = { word: string; meaning_ko: string; part_of_speech: string; phonetic: string; example_en: string; example_ko: string; mnemonic: string; overdue_days: number; status: string };
const POS: Record<string, string> = { noun: "명사", verb: "동사", adjective: "형용사", adverb: "부사", phrase: "구문", preposition: "전치사", conjunction: "접속사", pronoun: "대명사", interjection: "감탄사" };
// vocab.py grade 결과: 1 기억남 · 2 애매함 · 3 잊어버림
const GRADES: { r: string; label: string; cls: string }[] = [{ r: "3", label: "잊어버림", cls: "again" }, { r: "2", label: "애매함", cls: "hard" }, { r: "1", label: "기억남", cls: "good" }];

const speak = (t: string) => { try { speechSynthesis.cancel(); const u = new SpeechSynthesisUtterance(t); u.lang = "en-US"; u.rate = .9; speechSynthesis.speak(u); } catch { /* 음성 없음 */ } };

export function WordCard({ onMsg }: { onMsg: (m: string) => void }) {
  const [items, setItems] = useState<Word[] | null>(null);
  const [err, setErr] = useState("");
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState(0);

  const load = () => { setErr(""); invoke<{ items: Word[] }>("vocab_due").then(r => { setItems(r.items); setOpen(false); }).catch(e => setErr(String(e))); };
  useEffect(load, []);

  const w = items?.[0];
  const next = () => { if (items && items.length > 1) { setItems([...items.slice(1), items[0]]); setOpen(false); } };
  const grade = (r: string, label: string) => {
    if (!w || busy) return;
    setBusy(true);
    invoke<{ next_review: string }>("vocab_grade", { word: w.word, result: r })
      .then(g => { setItems(items!.slice(1)); setOpen(false); setDone(d => d + 1); onMsg(`${w.word} · ${label} → 다음 복습 ${g.next_review.slice(5).replace("-", "/")}`); })
      .catch(e => onMsg(`기록 실패: ${e}`)).finally(() => setBusy(false));
  };

  return <section className="dk-homelist dk-glass dk-word">
    <div className="dk-box-k"><b>오늘의 단어</b>{done > 0 && <span>오늘 {done}개 복습</span>}<em>{items ? `남은 ${items.length}` : "…"}</em></div>
    {err ? <div className="dk-word-none"><span>{err}</span><button className="dk-link" onClick={load}>다시 불러오기</button></div>
      : !items ? <div className="dk-word-none"><span>불러오는 중…</span></div>
      : !w ? <div className="dk-word-none"><span>오늘 복습할 단어를 다 했어요.</span><button className="dk-link" onClick={() => invoke("open_vocab").catch(e => onMsg(String(e)))}>단어 복습 앱 열기 →</button></div>
      : <>
        <div className="dk-word-main" onClick={() => setOpen(true)} title={open ? "" : "눌러서 뜻 보기"}>
          <div className="dk-word-en">
            <h2>{w.word}</h2>
            <button className="dk-x" title="발음 듣기" onClick={e => { e.stopPropagation(); speak(w.word); }}>🔊</button>
          </div>
          <div className="dk-word-sub">{[POS[w.part_of_speech] || w.part_of_speech, w.phonetic, w.overdue_days > 0 ? `${w.overdue_days}일 밀림` : ""].filter(Boolean).join(" · ")}</div>
          {open ? <div className="dk-word-ko">
            <b>{w.meaning_ko}</b>
            {w.example_en && <p>{w.example_en}{w.example_ko && <span>{w.example_ko}</span>}</p>}
            {w.mnemonic && <p className="dk-word-mn">💡 {w.mnemonic}</p>}
          </div> : <div className="dk-word-hide">뜻 보기</div>}
        </div>
        <div className="dk-word-btns">
          {open ? GRADES.map(g => <button key={g.r} className={`dk-btn ${g.cls}`} disabled={busy} onClick={() => grade(g.r, g.label)}>{g.label}</button>)
            : <><button className="dk-btn primary" onClick={() => setOpen(true)}>뜻 보기</button>{items.length > 1 && <button className="dk-btn" onClick={next}>다음 →</button>}</>}
        </div>
      </>}
  </section>;
}
