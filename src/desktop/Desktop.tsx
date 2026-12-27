// 바탕화면 모드 화면 ("desktop" 창): 위 = 이번 주 날짜 띠 + 시계, 가운데 = 고른 날의 할 일 카드, 아래 = Baro 기능 독
// 창은 바탕화면 아이콘 위·모든 앱 창 아래에 깔려 있음 (src-tauri/src/desktop.rs)
import { type CSSProperties, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { emit, listen } from "@tauri-apps/api/event";
import { type CalDb, type CalEvent, appUrl, dayList, eventsOn, isTimetree, repeatDates, shiftYmd, timeOf, ymd, paint } from "../app/calendar";
import { addTodo } from "../commands";
import { type Ledger, entryOf, wageGuess } from "../app/ledger";
import { ICONS } from "../icons";
import { marked } from "marked";
import { NoteGraph } from "../graph";
import { shortDir } from "../app/filekinds";
import { type Doc, loadDocs, rank } from "../notes";
import { Panel } from "./Panel";
import { TodoBoard } from "./TodoBoard";
import { AttChips, useTodoFiles } from "./TodoFiles";
import { CurriculumBoard } from "./CurriculumBoard";
import { WordCard } from "./WordCard";
import { DockApps, useDockHover } from "./DockApps";
import { DOCK, SCREENS, type View } from "./features";
import { AiPanel, CalendarPanel, ClipPanel, FilesPanel, MemoPanel, NotesPanel, WindowPanel } from "./panels";
import { type Area, type Layout, type PanelId, type Rect, PANELS, fit, reserve, restore, settle } from "./layout";

const DAYS = ["일", "월", "화", "수", "목", "금", "토"];
const WEEK = 7;      // 띠에 보이는 날 수 (오늘부터)
const BACK = 30;     // 밀린 할 일을 찾는 범위
const REFRESH = 60_000; // 노션 앱에서 바꾼 것도 1분 안에 (Baro·MCP에서 바꾼 것은 cal-changed로 바로)
// 독 버튼: panel이 있으면 바탕화면 패널로 열고, 없으면 런처를 그 기능으로

type Data = { events: CalEvent[]; dbs: CalDb[]; error: string | null; loaded?: boolean; range?: { start: string; end: string } }; // loaded: 노션에서 한 번이라도 받았는지, range: 받은 범위
// 메뉴 막대·Dock 자리 (WebKit의 screen.availTop은 표준 타입에 없음)
const availTop = (screen as Screen & { availTop?: number }).availTop ?? 0;
const TITLES: Record<PanelId, { title: string; icon: string }> = { calendar: { title: "캘린더", icon: "daily" }, clipboard: { title: "클립보드 기록", icon: "clip" }, memo: { title: "빠른 메모 · 오늘 Daily", icon: "memo" },
  files: { title: "파일 찾기", icon: "folder" }, window: { title: "창 · 시스템", icon: "max" }, notes: { title: "노트 검색 · 그래프", icon: "graph" }, ai: { title: "AI에게 묻기", icon: "ai" } };
// 주 모니터 창은 "desktop", 보조 모니터 창은 "desktop-1"… 패널 배치·보던 화면은 창마다 따로 기억
const LABEL = (() => { try { return getCurrentWindow().label; } catch { return "desktop"; } })();
const MAIN = LABEL === "desktop";
const SUFFIX = MAIN ? "" : `.${LABEL}`;
const STORE = `baro.desktop.panels${SUFFIX}`;
// 바탕화면 화면 세 개: 홈(지금 할 일 하나를 크게) · 할 일(그날 계획 전체) · 커리큘럼(다음 공부·분야별 진행). 마지막으로 본 화면을 기억
const SCREEN_KEY = `baro.desktop.screen${SUFFIX}`;
// 패널을 둘 수 있는 자리 (메뉴 막대 아래 ~ 독 위)
const area = (): Area => ({ w: window.innerWidth, h: window.innerHeight, top: Math.max(availTop, 28), bottom: Math.max(screen.height - availTop - screen.availHeight, 0) + 84 });
const loadLayout = (): Layout => { let v: unknown = null; try { v = JSON.parse(localStorage.getItem(STORE) ?? "null"); } catch { /* 저장된 배치 없음 */ } return restore(v, area()); };
const saveLayout = (l: Layout) => { try { localStorage.setItem(STORE, JSON.stringify(l)); } catch { /* 저장 못 해도 화면은 그대로 */ } };
// 노트 카드 자리 (styles.css .dk-note: 왼쪽 28, 위 110, 아래 100, 폭 min(440px, 30vw))
const noteRect = (): Rect => ({ x: 28, y: 110, w: Math.min(440, window.innerWidth * 0.3), h: window.innerHeight - 210 });
const fromYmd = (s: string) => new Date(+s.slice(0, 4), +s.slice(5, 7) - 1, +s.slice(8, 10));

export function Desktop() {
  const [now, setNow] = useState(() => new Date());
  const bar = useDockHover();
  const today = ymd(now);
  const [day, setDay] = useState(today);
  const [data, setData] = useState<Data>({ events: [], dbs: [], error: null });
  const [at, setAt] = useState(0); // 카드에 크게 보이는 할 일 (그날 목록의 몇 번째)
  const [text, setText] = useState("");
  const [scr, setScr] = useState<View>(() => { const v = localStorage.getItem(SCREEN_KEY); return v === "todo" || v === "study" ? v : "home"; });
  const go = (v: View) => { setScr(v); try { localStorage.setItem(SCREEN_KEY, v); } catch { /* 기억 못 해도 전환은 됨 */ } };
  const [msg, setMsg] = useState<string | null>(null);
  const seq = useRef(0);
  // 바탕 그래프: Obsidian 전체 노트 (처음 한 번 읽고, 커리큘럼 "새로 읽기"로 다시)
  const [vault, setVault] = useState<Doc[]>([]);
  const [note, setNote] = useState<Doc | null>(null);
  const noteHtml = useMemo(() => {
    if (!note) return "";
    const pw = note.meta.password;
    const md = (pw ? note.markdown.split(pw).join("••••••") : note.markdown).replace(/<!--[\s\S]*?-->/g, "");
    return marked.parse(md.trim() || "_내용이 없는 노트예요_", { async: false }) as string;
  }, [note]);
  const loadVault = () => loadDocs({ id: "__vault", name: "전체 노트", dir: "", kind: "notes" }).then(setVault).catch(() => {});
  useEffect(() => {
    loadVault();
    const un = listen("notes-changed", loadVault); // 공부 기록·실습 코드를 저장하면 그래프 색도 바로
    return () => { un.then(f => f()); };
  }, []);
  // 패널: 고정한 것은 다시 켜도 그 자리에. 고정 안 한 것은 바탕화면 빈 곳을 누르거나 Esc면 닫힘
  // 띄운 것끼리 겹치지 않게: 열거나 옮기기를 마치면 settle로 빈 곳에 맞춤 (방금 만진 패널이 비켜 감). 노트 카드도 자리 차지
  const noteOn = useRef(false);
  noteOn.current = !!note && scr !== "home"; // 홈에서는 노트가 오른쪽 카드 안에 떠서 자리 비킬 필요 없음
  const fixed = () => noteOn.current ? [noteRect()] : [];
  const [layout, setLayout] = useState<Layout>(() => settle(loadLayout(), PANELS, [], area()).layout);
  const [order, setOrder] = useState<PanelId[]>(PANELS); // 뒤에 있을수록 위
  const orderRef = useRef(order);
  orderRef.current = order;
  const change = (f: (l: Layout) => Layout, persist = true) => setLayout(l => { const n = f(l); if (persist) saveLayout(n); return n; });
  const set = (id: PanelId, p: Partial<Layout[PanelId]>, persist = true) => change(l => ({ ...l, [id]: { ...l[id], ...p } }), persist);
  const shut = useRef<PanelId[]>([]); // 자리가 모자라 닫은 패널 → 알림
  const fitAll = (l: Layout) => { const r = settle(l, orderRef.current, fixed(), area()); if (r.closed.length) shut.current = r.closed; return r.layout; };
  const tidy = () => change(fitAll);
  useEffect(() => { if (shut.current.length) { setMsg(`자리가 모자라 ${shut.current.map(id => TITLES[id].title).join(", ")} 패널을 닫았어요 · 📌 고정한 패널은 안 닫아요`); shut.current = []; } }, [layout]);
  const front = (id: PanelId) => {
    const o = orderRef.current;
    if (o[o.length - 1] !== id) { orderRef.current = [...o.filter(x => x !== id), id]; setOrder(orderRef.current); }
  };
  const show = (id: PanelId) => { front(id); change(l => fitAll({ ...l, [id]: { ...l[id], open: true } })); };
  const togglePanel = (id: PanelId) => { if (layout[id].open) set(id, { open: false, pinned: false }); else show(id); };
  useEffect(tidy, [note, scr]); // 노트 카드가 뜨면 왼쪽 패널이 비켜 감
  // 가운데 화면은 양옆 패널·노트 카드만큼 비켜 줌. 끄는 동안엔 그대로 (가운데가 따라 흔들리지 않게)
  const [dragging, setDragging] = useState(false);
  const lastRes = useRef({ l: 0, r: 0 });
  if (!dragging) lastRes.current = reserve([...PANELS.filter(id => layout[id].open).map(id => layout[id].rect), ...fixed()], window.innerWidth);
  const padL = lastRes.current.l ? lastRes.current.l + 28 : 28, padR = lastRes.current.r ? lastRes.current.r + 28 : 28;
  const narrow = lastRes.current.l > 0 || lastRes.current.r > 0; // 이전·다음 카드는 가운데 밖으로 삐져나와서, 양옆에 뭐가 있으면 숨김
  // 빈 곳·Esc: 고정 안 한 패널 닫고, 단축키로 앞에 올라와 있었으면 다시 앱 창 아래로
  const closeLoose = () => { change(l => { const n = { ...l }; for (const id of PANELS) if (n[id].open && !n[id].pinned) n[id] = { ...n[id], open: false }; return n; }); invoke("desktop_lower"); };
  // 노트 패널을 어떤 노트 검색(또는 전체 그래프)으로 열지. 단축키·런처 검색에서 정해 줌
  const [notesAt, setNotesAt] = useState({ id: "__vault", graph: false, n: 0 });
  const openPanel = (p: string) => {
    // "screen:home|todo|study": 바탕화면 화면 전환 (헤이 맥 "바로 커리큘럼 열어줘" → baro://screen/study)
    if (p.startsWith("screen:")) { const v = p.slice(7); if (v === "home" || v === "todo" || v === "study") go(v); return; }
    // "ledger": 알바 가계부는 할 일 화면 안의 상자 → 할 일로 가서 그 상자를 보여 주고 잠깐 강조
    if (p === "ledger") {
      go("todo");
      setTimeout(() => { const el = document.querySelector(".dk-time"); if (!el) return; el.scrollIntoView({ block: "center", behavior: "smooth" }); el.classList.add("dk-flash"); setTimeout(() => el.classList.remove("dk-flash"), 1600); }, 250);
      return;
    }
    const id = (p.startsWith("notes") || p === "graph" ? "notes" : p) as PanelId;
    if (!PANELS.includes(id)) return;
    if (id === "notes") setNotesAt(o => ({ id: p.startsWith("notes:") ? p.slice(6) : "__vault", graph: p === "graph", n: o.n + 1 }));
    show(id);
  };
  useEffect(() => {
    const take = () => invoke<string | null>("desktop_take_pending").then(p => { if (p) openPanel(p); });
    if (!MAIN) return; // 단축키로 부른 패널은 주 모니터 창에서만 염
    take();
    const un = listen("open-panel", take);
    return () => { un.then(f => f()); };
  }, []);
  useEffect(() => {
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { setNote(null); closeLoose(); } };
    const resize = () => change(l => { const n = { ...l }; for (const id of PANELS) n[id] = { ...n[id], rect: fit(n[id].rect, area()) }; return fitAll(n); });
    window.addEventListener("keydown", key); window.addEventListener("resize", resize);
    return () => { window.removeEventListener("keydown", key); window.removeEventListener("resize", resize); };
  }, []);

  // 읽는 범위: 오늘 기준(밀린 일 30일 전 ~ 7일 뒤) + 달력에서 고른 날과 그 뒤 7일("다가오는 일")까지
  // (예전에는 오늘 기준만 읽어서, 달력에서 먼 날을 고르면 그날 일정이 있어도 "할 일이 없어요"로 나왔음)
  const dayRef = useRef(day);
  dayRef.current = day;
  const loaded = useRef<{ start: string; end: string } | null>(null);
  const range = (d: string) => {
    const t = ymd(new Date());
    const a = shiftYmd(t, -BACK), b = shiftYmd(t, WEEK), c = shiftYmd(d, -1), e = shiftYmd(d, WEEK);
    return { start: c < a ? c : a, end: e > b ? e : b };
  };
  const load = () => {
    const my = ++seq.current;
    const r = range(dayRef.current);
    loaded.current = r;
    return invoke<Data>("notion_events", { ...r, fresh: false })
      .then(d => { if (my === seq.current) setData({ events: paint(d.events), dbs: d.dbs, error: null, loaded: true, range: r }); })
      .catch(e => { if (my === seq.current) setData(o => ({ ...o, loaded: true, range: r, error: String(e) === "NO_ACCOUNT" ? "노션 계정이 연결되지 않았어요 · 런처의 캘린더에서 연결" : String(e) })); });
  };
  useEffect(() => {
    load();
    const tick = setInterval(() => setNow(new Date()), 10_000);
    const poll = setInterval(load, REFRESH);
    const un = listen("cal-changed", () => load()); // 런처에서 추가·수정·완료하면 바로
    // 바탕화면 창은 포커스를 거의 안 받아서, 화면에 다시 보일 때도 새로 읽기
    const seen = () => { if (document.visibilityState === "visible") load(); };
    window.addEventListener("focus", load);
    document.addEventListener("visibilitychange", seen);
    return () => { clearInterval(tick); clearInterval(poll); un.then(f => f()); window.removeEventListener("focus", load); document.removeEventListener("visibilitychange", seen); };
  }, []);
  // 자정이 지나면 고른 날도 새 오늘로
  const prevToday = useRef(today);
  useEffect(() => { if (prevToday.current !== today) { if (day === prevToday.current) setDay(today); prevToday.current = today; load(); } }, [today]);
  useEffect(() => setAt(0), [day]);
  // 고른 날이 읽어 둔 범위 밖이면 그 날까지 다시 읽기
  useEffect(() => {
    const r = range(day), l = loaded.current;
    if (l && (r.start < l.start || r.end > l.end)) load();
  }, [day]);
  useEffect(() => { if (!msg) return; const t = setTimeout(() => setMsg(null), 4000); return () => clearTimeout(t); }, [msg]);

  // 고른 날까지 받아 왔나: 먼 날을 고르고 다시 읽는 동안은 "할 일이 없어요" 대신 불러오는 중으로
  const want = range(day);
  const ready = !!data.loaded && !!data.range && data.range.start <= want.start && data.range.end >= want.end;
  const list = dayList(data.events, day, today);
  const pos = Math.max(0, Math.min(at, list.length - 1));
  const cur = list[pos];
  const heroFiles = useTodoFiles(cur ? [cur] : []).map[cur?.id ?? ""] ?? [];
  // 지금 할 일 제목과 맞는 노트 (그래프에서 진하게). 없으면 전부 같은 밝기
  // 로컬 그래프를 맞출 빈 곳: 위 날짜 막대 아래 ~ 아래 도구 막대 위, 홈이면 오른쪽 카드 열 왼쪽까지 (좁은 창에서 카드가 화면 전체면 무시)
  const freeArea = () => {
    const box = (sel: string) => document.querySelector(sel)?.getBoundingClientRect();
    const card = scr === "home" ? box(".dk-center")?.left : undefined;
    return { left: padL, top: (box(".dk-top")?.bottom ?? 0) + 8, right: (card && card > innerWidth / 2 ? card : innerWidth - padR) - 20, bottom: (box(".dk-dock")?.top ?? innerHeight) - 8 };
  };
  const related = useMemo(() => {
    const hit = cur ? rank(vault, cur.title).slice(0, 40) : [];
    return hit.length ? new Set(hit.map(d => d.file)) : null;
  }, [vault, cur?.title]);
  const left = list.filter(e => !e.done).length;
  const week = Array.from({ length: WEEK }, (_, i) => shiftYmd(today, i));
  // 키보드: ⌘1 홈 · ⌘2 할 일 · ⌘3 커리큘럼 · ←/→ 이전·다음 할 일 (글 입력 중에는 ←→ 그대로)
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.metaKey && (e.key === "1" || e.key === "2" || e.key === "3")) { e.preventDefault(); go(e.key === "1" ? "home" : e.key === "2" ? "todo" : "study"); return; }
      const t = e.target as HTMLElement;
      if (e.metaKey || e.altKey || e.ctrlKey || t.closest("input, textarea, [contenteditable]") || list.length < 2) return;
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") { e.preventDefault(); setAt(a => (Math.min(a, list.length - 1) + (e.key === "ArrowLeft" ? -1 : 1) + list.length) % list.length); }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [list.length]);
  const lateList = data.events.filter(e => (e.end ?? e.start).slice(0, 10) < today && (e.end ?? e.start).slice(0, 10) >= shiftYmd(today, -BACK) && e.done === false); // 먼 과거 날을 골라 더 읽어도 밀린 일은 30일까지만
  const late = lateList.length;
  // 할 일 화면 "다가오는 일": 고른 날 다음부터 7일 안의 안 한 일
  const upcoming = data.events.filter(e => e.done !== true && e.start.slice(0, 10) > day && e.start.slice(0, 10) <= shiftYmd(day, WEEK)).slice(0, 6);
  const dbOf = (e: CalEvent) => data.dbs.find(d => d.id === e.db_id);

  const toggleDone = async (e: CalEvent) => {
    const db = dbOf(e);
    if (!db?.done_prop || e.done === null) return;
    setData(o => ({ ...o, events: o.events.map(x => x.id === e.id ? { ...x, done: !e.done } : x) })); // 먼저 화면에 반영
    try {
      await invoke("notion_done", { account: e.account, page: e.id, prop: db.done_prop, done: !e.done });
      setMsg(e.done ? `완료 취소: ${e.title}` : `✓ 완료: ${e.title}`);
    } catch (err) { setMsg(`노션 저장 실패: ${err}`); }
    emit("cal-changed").catch(() => load()); // 이 화면(위 listen에서 다시 읽음)과 달력 패널·런처까지
  };
  // 할 일 화면에서 추가할 날짜·시각: 시작은 늘 오늘부터 (추가하고 나면 다시 오늘). 글에 "내일", "3시"처럼 적으면 글이 먼저
  const [addDate, setAddDate] = useState(day);
  const [addTime, setAddTime] = useState("");
  const [addEnd, setAddEnd] = useState(""); // 끝나는 날 (비우면 하루)
  useEffect(() => { setAddDate(day); setAddEnd(""); }, [day]); // 캘린더에서 고른 날이 추가 시작 날짜 (자정에 오늘로 바뀌면 같이)
  // 알바 가계부(ledger.json): 시급을 붙인 일정. 일정을 새로 읽으면 제목·시간을 맞춤
  const [ledger, setLedger] = useState<Ledger>({});
  useEffect(() => { invoke<Ledger>("ledger_all").then(setLedger).catch(() => {}); }, []);
  useEffect(() => {
    const items = data.events.filter(e => ledger[e.id]).map(e => [e.id, e.title, e.start, e.end]);
    if (items.length) invoke<Ledger>("ledger_sync", { items }).then(setLedger).catch(() => {});
  }, [data.events]); // eslint-disable-line react-hooks/exhaustive-deps
  const ledgerMark = (e: CalEvent, on: boolean) =>
    invoke<Ledger>("ledger_set", { id: e.id, entry: on ? entryOf(e, wageGuess(ledger, e.title)) : null }).then(setLedger).catch(err => setMsg(`가계부 저장 실패: ${err}`));
  const ledgerRemove = (id: string) => invoke<Ledger>("ledger_set", { id, entry: null }).then(setLedger).catch(err => setMsg(`가계부 저장 실패: ${err}`));
  const ledgerWageTitle = (title: string, wage: number | null, onlyEmpty = true) =>
    invoke<Ledger>("ledger_wage_title", { title, wage, onlyEmpty }).then(setLedger).catch(err => setMsg(`가계부 저장 실패: ${err}`));
  // 가계부에 있는 제목과 같은 시간 정해진 일정인데 아직 안 넣은 것 (복사해 만든 알바 등) → "모두 넣기"
  const ledgerTitles = new Set(Object.values(ledger).map(x => x.title));
  const ledgerMissing = data.events.filter(e => !ledger[e.id] && ledgerTitles.has(e.title) && e.start.length > 10 && e.end && e.end.length > 10);
  const ledgerAddMissing = () => invoke<Ledger>("ledger_add_many", { items: ledgerMissing.map(e => [e.id, entryOf(e, wageGuess(ledger, e.title))]) })
    .then(l => { setLedger(l); setMsg(`가계부에 ${ledgerMissing.length}개 넣었어요`); }).catch(err => setMsg(`가계부 저장 실패: ${err}`));
  const ledgerWage = (id: string, wage: number | null) => invoke<Ledger>("ledger_wage", { id, wage }).then(setLedger).catch(err => setMsg(`가계부 저장 실패: ${err}`));
  // 추가 칸의 "₩ 알바": 끝 시각을 받고, 만든 일정을 바로 가계부에 (시급은 같은 제목의 마지막 시급, 없으면 나중에 입력)
  const [addPay, setAddPay] = useState(false);
  const [addEndTime, setAddEndTime] = useState("");
  const [addWage, setAddWage] = useState(""); // 시급(원). 비우면 같은 제목의 마지막 시급
  // 추가 칸의 "↻ 반복": 시작 날짜부터 끝 날짜까지 고른 요일마다 같은 일정을 한 번에 만듦
  const [addRep, setAddRep] = useState(false);
  const [repDays, setRepDays] = useState<number[]>([]);
  const [repUntil, setRepUntil] = useState("");
  const repList = addRep ? repeatDates(addDate, repUntil, repDays) : [];
  const add = async (date = day, time = "", until = "") => {
    const t = text.trim();
    if (!t) return;
    if (addPay && (!time || !addEndTime)) { setMsg("알바는 시작·끝 시각을 넣어 주세요 (일한 시간을 세요)"); return; }
    const dates = addRep ? repeatDates(date || day, repUntil, repDays) : [date || day];
    if (!dates.length) { setMsg("반복할 요일과 끝 날짜를 골라 주세요"); return; }
    setText(""); setMsg(dates.length > 1 ? `노션에 ${dates.length}개 저장 중…` : "노션에 저장 중…");
    const typed = addWage.trim() ? Math.max(0, Math.round(+addWage)) : null;
    // 가계부는 다 만든 뒤 한 번에 저장 (여러 개를 동시에 쓰다 서로 덮어쓰지 않게)
    const made: [string, { title: string; start: string; end: string | null; wage: number | null }][] = [];
    const onCreated = addPay ? (id: string, title: string, start: string, end: string | null) => {
      made.push([id, { title, start, end, wage: typed !== null && Number.isFinite(typed) ? typed : wageGuess(ledger, title) }]);
    } : undefined;
    let last = "", done = 0;
    try {
      for (const d of dates) { last = await addTodo(t, d, time || null, addPay || addRep ? null : until || null, addPay ? addEndTime : null, onCreated); done++; }
    } catch (e) {
      if (!done) setText(t);
      setMsg((done ? `${done}/${dates.length}개 만들고 멈췄어요 · ` : "") + String(e).replace(/^Error: /, ""));
    }
    if (made.length) {
      const wage = made[0][1].wage, title = made[0][1].title;
      invoke<Ledger>("ledger_add_many", { items: made })
        .then(l => wage !== null ? invoke<Ledger>("ledger_wage_title", { title, wage, onlyEmpty: true }) : l) // 시급을 적었으면 같은 제목의 빈 시급도 채움
        .then(setLedger).catch(err => setMsg(`가계부 저장 실패: ${err}`));
    }
    if (done === dates.length) {
      setMsg((dates.length > 1 ? `✓ 노션에 ${dates.length}개 추가: ${t} (${dates[0].slice(5)} ~ ${dates[dates.length - 1].slice(5)})` : last) + (addPay ? " · 가계부에 넣었어요" : ""));
      setAddDate(day); setAddTime(""); setAddEnd(""); setAddEndTime(""); setAddPay(false); setAddWage(""); setAddRep(false);
    }
  };

  const d = fromYmd(day);
  const dayName = `${d.getMonth() + 1}월 ${d.getDate()}일 ${DAYS[d.getDay()]}요일`;
  const rel = day === today ? "오늘" : day === shiftYmd(today, 1) ? "내일" : dayName;
  return (
    <div className={`dk ${scr}${note ? " noting" : ""}${narrow ? " narrow" : ""}`} onPointerDown={e => { if (e.target === e.currentTarget || (e.target as HTMLElement).closest(".dk-bgraph")) closeLoose(); }} style={{ paddingTop: Math.max(availTop, 28) + 14, paddingLeft: padL, paddingRight: padR, paddingBottom: Math.max(screen.height - availTop - screen.availHeight, 0) + 18,
      ...({ "--pt": `${Math.max(availTop, 28) + 14}px`, "--pb": `${Math.max(screen.height - availTop - screen.availHeight, 0) + 18}px`, "--pl": `${padL}px`, "--pr": `${padR}px` } as CSSProperties) }}>
      <header className="dk-top dk-glass">
        <div className="dk-days">
          {week.map((w, i) => {
            const n = eventsOn(data.events, w).filter(e => !e.done).length;
            const wd = fromYmd(w).getDay();
            return (
              <button key={w} className={`dk-day${w === day ? " on" : ""}${w === today ? " today" : ""}${wd === 0 ? " sun" : wd === 6 ? " sat" : ""}`} onClick={() => setDay(w)}>
                <span className="dk-wd">{i === 0 ? "오늘" : DAYS[wd]}</span>
                <span className="dk-dn">{+w.slice(8)}</span>
                {n > 0 && <span className="dk-dots">{Array.from({ length: Math.min(n, 3) }, (_, k) => <i key={k} />)}</span>}
              </button>
            );
          })}
        </div>
        <div className="dk-side">
          {late > 0 && <button className="dk-badge" onClick={() => setDay(today)}>밀린 할 일 {late}</button>}
          <div className="dk-clock">
            <b>{`${now.getHours()}`.padStart(2, "0")}:{`${now.getMinutes()}`.padStart(2, "0")}</b>
            <span>{now.getMonth() + 1}월 {now.getDate()}일 {DAYS[now.getDay()]}요일</span>
          </div>
        </div>
      </header>

      {/* 바탕 전체: Obsidian 노트 그래프가 천천히 떠다님. 지금 할 일과 관련된 노트는 진하게, 누르면 그 노트와 바로 연결된 노트만 화면 가득(로컬 그래프) + 노트 카드, 두 번 누르면 Obsidian (✕·Esc면 전체) */}
      <div className={`dk-bgraph${note ? " local" : ""}`}>
        <NoteGraph docs={vault} matches={note ? null : related} selected={note ?? undefined} cacheKey="dk-bg" local={note ? 1 : 0} smooth fitArea={note ? freeArea : undefined} onSelect={setNote}
          onOpen={d => invoke("open_url", { url: `obsidian://open?path=${encodeURIComponent(d.file)}` })} />
      </div>
      {/* 고른 노트: 본문을 그대로 읽을 수 있는 카드 (스크롤). 비밀번호가 적힌 노트는 가림 */}
      {note && scr !== "home" && <aside className="dk-note dk-glass">
        <header>
          <div><b>{note.name}</b><small>{shortDir(note.file)}</small></div>
          <button className="dk-btn" onClick={() => invoke("open_url", { url: `obsidian://open?path=${encodeURIComponent(note.file)}` })}>Obsidian에서 열기</button>
          <button className="dk-x" onClick={() => setNote(null)} title="닫기">✕</button>
        </header>
        <article className="md dk-note-md" key={note.file} dangerouslySetInnerHTML={{ __html: noteHtml }} />
      </aside>}

      {scr === "home" ? <main className="dk-center">
        {/* 히어로: 고른 할 일을 그림 카드에 크게. 양옆에 이전·다음 할 일 카드가 살짝 보임 */}
        <section className="dk-stage">
          {list.length > 1 && <>
            <button className="dk-peek l" onClick={() => setAt(a => (a - 1 + list.length) % list.length)} title="이전 할 일">
              <span>{list[(pos - 1 + list.length) % list.length].title}</span></button>
            <button className="dk-peek r" onClick={() => setAt(a => (a + 1) % list.length)} title="다음 할 일">
              <span>{list[(pos + 1) % list.length].title}</span></button>
          </>}
          {/* 홈에서 그래프 노트를 누르면: 이 카드가 그 노트 내용으로 (✕ 또는 Esc면 다시 할 일) */}
          {note ? <article className="dk-hero-card dk-notecard">
            <div className="dk-hero-top">
              <span className="dk-chip">노트</span>
              <span className="dk-count">{shortDir(note.file)}</span>
              <button className="dk-x" onClick={() => setNote(null)} title="할 일로 돌아가기">✕</button>
            </div>
            <h1>{note.name}</h1>
            <article className="md dk-note-md" key={note.file} dangerouslySetInnerHTML={{ __html: noteHtml }} />
            <div className="dk-acts">
              <button className="dk-btn primary" onClick={() => invoke("open_url", { url: `obsidian://open?path=${encodeURIComponent(note.file)}` })}>Obsidian에서 열기</button>
              <button className="dk-btn" onClick={() => setNote(null)}>할 일로 돌아가기</button>
            </div>
          </article> : <article className="dk-hero-card">
            <div className="dk-hero-top">
              <span className="dk-chip">{rel}{rel !== dayName && <em>{dayName}</em>}</span>
              {list.length > 0 && <span className="dk-count">남은 {left} · 전체 {list.length}</span>}
            </div>
            {!ready ? <div className="dk-hero"><span className="dk-skel" style={{ fontSize: 48 }} /><span className="dk-skel sm" /></div> : data.error ? <p className="dk-empty">{data.error}</p> : cur ? <>
              <div className="dk-hero">
                <span className="dk-when">{rel} · {cur.start.slice(0, 10) < today ? `밀림 · ${+cur.start.slice(5, 7)}/${+cur.start.slice(8, 10)}` : timeOf(cur)}
                  {cur.end && cur.end.slice(0, 10) !== cur.start.slice(0, 10) && ` ~ ${+cur.end.slice(5, 7)}/${+cur.end.slice(8, 10)}`}</span>
                <h1 className={cur.done ? "done" : ""}>{cur.title}</h1>
                <span className="dk-meta"><i style={{ background: cur.color || "var(--accent)" }} />{cur.account} · {cur.db}</span>
              </div>
              <div className="dk-acts">
                {cur.done !== null && dbOf(cur)?.done_prop && <button className="dk-btn primary" onClick={() => toggleDone(cur)}>{cur.done ? "완료 취소" : "완료 →"}</button>}
                <button className="dk-btn" onClick={() => invoke("open_url", { url: appUrl(cur) })}>{isTimetree(cur) ? "TimeTree에서 열기" : "노션에서 열기"}</button>
              </div>
              {!!heroFiles.length && <div className="dk-att ro"><AttChips files={heroFiles} /></div>}
              {list.length > 1 && <div className="dk-pager">{list.map((e, i) => <button key={e.id} className={i === pos ? "on" : ""} onClick={() => setAt(i)} title={e.title} />)}</div>}
            </> : <div className="dk-hero"><h1 className="dk-none">{rel} 할 일이 없어요</h1><span className="dk-meta">아래에 적으면 노션에 바로 추가돼요</span></div>}
          </article>}
        </section>

        {/* 홈 오른쪽: 그날 할 일 짧게 (누르면 위 카드로) + 빠른 추가를 한 카드로 (카드 하나만큼 높이를 아껴 낮은 모니터에서도 안 겹치게) */}
        <section className={`dk-homelist dk-glass dk-today${ready && list.length > 0 ? "" : " empty"}`}>
          {ready && list.length > 0 && <><div className="dk-box-k"><b>{rel} 할 일</b><em>{list.length - left}/{list.length} 완료</em></div>
          <ul className="dk-rows">
            {list.slice(0, 6).map((e, i) => (
              <li key={e.id} className={`${i === pos ? "on" : ""}${e.done ? " done" : ""}`} onClick={() => setAt(i)}>
                <span className="dk-tag">{i === pos ? "지금" : e.start.slice(0, 10) < today ? "밀림" : timeOf(e)}</span>
                <i style={{ background: e.color || "var(--accent)" }} />
                <span className="dk-lt">{e.title}</span>
                <button className="dk-check" disabled={e.done === null || !dbOf(e)?.done_prop} title={e.done ? "완료 취소" : "완료"} onClick={ev => { ev.stopPropagation(); toggleDone(e); }}>{e.done ? "✓" : ""}</button>
              </li>
            ))}
            {list.length > 6 && <li className="dk-blank" onClick={() => go("todo")}>외 {list.length - 6}개 · 할 일 화면에서 보기 →</li>}
          </ul></>}
          <div className="dk-quick">
            <input className="dk-add" value={text} placeholder={`${rel}에 할 일 추가 · 예: 3시 회의, 내일 장보기 (Enter)`}
              onChange={e => setText(e.target.value)} onKeyDown={e => { if (e.key === "Enter" && !e.nativeEvent.isComposing) add(); }} />
            <button className="dk-btn" onClick={() => go("todo")}>{rel} 계획 보기 →</button>
          </div>
        </section>
        <WordCard onMsg={setMsg} />
        {/* 다가오는 일: 고른 날 다음 7일 안의 안 한 일 (누르면 그날로) */}
        {ready && upcoming.length > 0 && <section className="dk-homelist dk-glass dk-up">
          <div className="dk-box-k"><b>다가오는 일</b><em>{upcoming.length}</em></div>
          <ul className="dk-rows">
            {upcoming.map(e => (
              <li key={e.id} onClick={() => setDay(e.start.slice(0, 10))}>
                <span className="dk-tag">{+e.start.slice(5, 7)}/{+e.start.slice(8, 10)}</span>
                <span className="dk-lt">{e.title}</span>
                <span className="dk-lm">{timeOf(e)}</span>
              </li>
            ))}
          </ul>
        </section>}
      </main> : scr === "study" ? <CurriculumBoard onReload={loadVault} /> : <TodoBoard {...{ onMsg: setMsg, list, pos, setAt, cur, today, rel, dayName, left, late: lateList, upcoming, loading: !ready, dbOf, toggleDone, error: data.error, setDay, ledger, ledgerMark, ledgerWage, ledgerRemove, ledgerWageTitle, ledgerMissing: ledgerMissing.length, ledgerAddMissing, monthOf: day.slice(0, 7), calendar: <CalendarPanel day={day} onDay={setDay} onMsg={setMsg} />, addInput: <div className="dk-addbox">
            <input className="dk-add" value={text} placeholder="할 일 적고 Enter · 날짜·시각은 아래에서"
              onChange={e => setText(e.target.value)} onKeyDown={e => { if (e.key === "Enter" && !e.nativeEvent.isComposing) add(addDate, addTime, addEnd); }} />
            <div className="dk-addrow">
              <input className="dk-add dk-when-in" type="date" value={addDate} title="시작 날짜" onChange={e => { const v = e.target.value || day; setAddDate(v); if (addEnd && addEnd <= v) setAddEnd(""); }} />
              {addRep ? null : addEnd ? <>
                <span className="dk-tilde">~</span>
                <input className="dk-add dk-when-in" type="date" value={addEnd} min={shiftYmd(addDate, 1)} title="끝나는 날" onChange={e => setAddEnd(e.target.value > addDate ? e.target.value : "")} />
                <button className="dk-link" onClick={() => setAddEnd("")}>하루만</button>
              </> : <button className="dk-link" onClick={() => setAddEnd(shiftYmd(addDate, 1))}>+ 끝나는 날</button>}
              {addTime ? <>
                <input className="dk-add dk-when-in" type="time" value={addTime} title="시각" onChange={e => setAddTime(e.target.value)} />
                {addPay && <><span className="dk-tilde">~</span><input className="dk-add dk-when-in" type="time" value={addEndTime} title="끝 시각 (일한 시간 계산)" onChange={e => setAddEndTime(e.target.value)} />
                  <input className="dk-add dk-when-in dk-wage-in" type="number" min={0} step={10} value={addWage} onChange={e => setAddWage(e.target.value)}
                    placeholder={(() => { const g = wageGuess(ledger, text.trim()); return g ? `시급 ${g.toLocaleString("ko-KR")}` : "시급(원)"; })()} title="시급(원) · 비우면 같은 제목의 마지막 시급" /></>}
                {!addPay && <button className="dk-link" onClick={() => setAddTime("")}>하루 종일로</button>}
              </> : <button className="dk-link" onClick={() => setAddTime("09:00")}>+ 시각 추가</button>}
              <button className={`dk-link dk-pay${addRep ? " on" : ""}`} title="고른 요일마다 같은 일정을 끝 날짜까지 한 번에 만들어요"
                onClick={() => { const on = !addRep; setAddRep(on); if (on) { setAddEnd(""); setRepDays([fromYmd(addDate).getDay()]); setRepUntil(shiftYmd(addDate, 27)); } }}>↻ 반복{addRep ? " ✓" : ""}</button>
              <button className={`dk-link dk-pay${addPay ? " on" : ""}`} title="알바 가계부에 넣기: 시작·끝 시각으로 일한 시간을 세고, 시급은 나중에 넣어도 돼요"
                onClick={() => { const on = !addPay; setAddPay(on); if (on) { setAddEnd(""); if (!addTime) setAddTime("09:00"); if (!addEndTime) setAddEndTime(addTime ? addTime : "18:00"); } }}>₩ 알바{addPay ? " ✓" : ""}</button>
              <button className="dk-btn primary" disabled={!text.trim() || (addRep && !repList.length)} onClick={() => add(addDate, addTime, addEnd)}>{addRep && repList.length ? `${repList.length}개 추가` : "추가"}</button>
            </div>
            {addRep && <div className="dk-addrow dk-reprow">
              {DAYS.map((n, i) => <button key={n} className={`dk-repday${repDays.includes(i) ? " on" : ""}`}
                onClick={() => setRepDays(repDays.includes(i) ? repDays.filter(x => x !== i) : [...repDays, i])}>{n}</button>)}
              <span className="dk-tilde">~</span>
              <input className="dk-add dk-when-in" type="date" value={repUntil} min={addDate} title="반복 끝 날짜 (이 날 포함)" onChange={e => setRepUntil(e.target.value)} />
              <span className="dk-repn">{repList.length ? `${repList.length}번${repList.length >= 60 ? " (최대)" : ""}` : "요일을 골라 주세요"}</span>
            </div>}
          </div> }} />}

      {PANELS.filter(id => layout[id].open).map(id => (
        <Panel key={id} title={TITLES[id].title} icon={TITLES[id].icon} rect={layout[id].rect} pinned={layout[id].pinned} z={10 + order.indexOf(id)}
          onRect={r => { setDragging(true); set(id, { rect: fit(r, area()) }, false); }} onDone={() => { setDragging(false); tidy(); }} onFront={() => front(id)}
          onPin={() => set(id, { pinned: !layout[id].pinned })} onClose={() => set(id, { open: false, pinned: false })}
          onLauncher={() => invoke("open_launcher", { action: id === "notes" ? (notesAt.id === "__vault" ? "graph" : `note:${notesAt.id}`) : id === "window" ? "baro" : id })}>
          {id === "calendar" ? <CalendarPanel day={day} onDay={setDay} onMsg={setMsg} /> : id === "clipboard" ? <ClipPanel onMsg={setMsg} />
            : id === "files" ? <FilesPanel onMsg={setMsg} /> : id === "window" ? <WindowPanel onMsg={setMsg} />
            : id === "ai" ? <AiPanel onMsg={setMsg} />
            : id === "notes" ? <NotesPanel key={notesAt.n} initial={notesAt.id} graph={notesAt.graph} onMsg={setMsg} /> : <MemoPanel onMsg={setMsg} />}
        </Panel>
      ))}

      <nav ref={bar} className="dk-dock dk-glass">
        <div className="dk-seg">{SCREENS.map(v => { const Svg = ICONS[v.icon]; return <button key={v.id} className={`dk-tab dk-scr${scr === v.id ? " on" : ""}`} aria-label={v.label} onClick={() => go(v.id)}>
          <Svg size={20} strokeWidth={2} /><span>{v.label}</span></button>; })}</div>
        <span className="dk-sep" />
        {DOCK.map(b => {
          const Svg = ICONS[b.icon];
          const on = b.panel && layout[b.panel].open;
          return <button key={b.action} className={`dk-tab${on ? " on" : ""}`} aria-label={b.label} title={b.panel ? (on ? "닫기" : "바탕화면에 열기") : "런처로 열기"}
            onClick={() => b.panel ? togglePanel(b.panel) : invoke("open_launcher", { action: b.action })}>
            <Svg size={20} strokeWidth={2} /><span>{b.label}</span>
            {b.panel && layout[b.panel].pinned && <i className="dk-pinned" />}</button>;
        })}
        <DockApps onMsg={setMsg} />
        <span className="dk-sep" />
        <button className="dk-tab" title="바탕화면 모드 끄기 (메뉴 막대 Baro 아이콘에서 다시 켜기)" onClick={() => invoke("desktop_set", { on: false })}>
          {(() => { const P = ICONS.power; return <P size={20} strokeWidth={2} />; })()}<span>끄기</span></button>
      </nav>
      {msg && <div className="dk-toast dk-glass">{msg}</div>}
    </div>
  );
}
