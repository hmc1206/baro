// 앱 줄: 넣어 둔 앱 + 켜져 있는 앱. 누르면 열기, 우클릭하면 창 고르기·종료·고정·순서 바꾸기
// 두 곳에서 씀: 바탕화면 아래 줄(DockApps)과, macOS Dock 대신 어디서나 나오는 독 창(FloatDock)
// 목록 저장·열기·종료는 src-tauri/src/dock.rs, 독 창과 macOS Dock 숨기기는 dockbar.rs
import { type CSSProperties, type PointerEvent as ReactPointerEvent, type WheelEvent, useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { iconFor } from "../commands";
import { ICONS } from "../icons";
import { DOCK, SCREENS, magnify, share, topChip, turnTo } from "./features";

type DockApp = { path: string; name: string; exists: boolean; running: boolean; pinned: boolean; badge: string };
type Win = { pid: number; index: number; title: string; minimized: boolean };
type Menu = { path: string; x: number; y: number };
const isFinder = (p: string) => p.endsWith("/Finder.app"); // Finder는 끌 수 없음
type Found = { name: string; path: string };
const POLL = 5000; // 켜진 앱 점을 다시 확인하는 간격

function AppIcon({ path }: { path: string }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => { let on = true; iconFor(path).then(s => { if (on) setSrc(s); }); return () => { on = false; }; }, [path]);
  const Svg = ICONS.app;
  return src ? <img src={src} alt="" draggable={false} /> : <Svg size={20} strokeWidth={2} />;
}

function AppPicker({ picked, onToggle, onClose }: { picked: string[]; onToggle: (path: string) => void; onClose: () => void }) {
  const [q, setQ] = useState("");
  const [list, setList] = useState<Found[]>([]);
  useEffect(() => {
    let on = true;
    invoke<Found[]>("apps", { q }).then(v => { if (on) setList(v.filter(a => a.path.endsWith(".app"))); }).catch(() => {});
    return () => { on = false; };
  }, [q]);
  return createPortal(
    <div className="dk-pick-back" onMouseDown={onClose}>
      <div className="dk-pick dk-glass dk-apppick" role="dialog" aria-label="바탕화면 줄에 넣을 앱 고르기" onMouseDown={e => e.stopPropagation()}
        onKeyDown={e => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Escape") { e.stopPropagation(); onClose(); }
          if (e.key === "Enter" && q.trim() && list[0]) onToggle(list[0].path);
        }}>
        <input autoFocus className="dk-pin dk-pick-q" value={q} placeholder="앱 이름 · 누르면 넣고, 다시 누르면 빼요 · Esc 닫기" onChange={e => setQ(e.target.value)} />
        <ul className="dk-pick-res" onMouseDown={e => e.preventDefault()}>{/* 눌러도 입력창 포커스 유지 (Esc·Enter가 계속 먹게) */}
          {list.map(a => <li key={a.path} className={picked.includes(a.path) ? "on" : ""} onClick={() => onToggle(a.path)}>
            <span className="dk-app-ic"><AppIcon path={a.path} /></span>
            <span className="dk-pick-main"><span className="dk-att-name">{a.name}</span></span>
            <span className="dk-pick-side">{picked.includes(a.path) && <b>✓ 넣음</b>}</span>
          </li>)}
          {!list.length && <li className="dk-pick-none">찾는 앱이 없어요</li>}
        </ul>
      </div>
    </div>, document.body);
}

// 바깥을 누르거나 Esc면 닫기. keep: 눌러도 닫지 않을 곳 (스스로 여닫는 버튼)
function useDismiss(open: boolean, close: () => void, keep?: string) {
  const el = useRef<HTMLDivElement>(null);
  const fn = useRef(close); fn.current = close;
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); fn.current(); } };
    const down = (e: PointerEvent) => { const t = e.target as Element; if (!el.current?.contains(t) && !(keep && t.closest(keep))) fn.current(); };
    window.addEventListener("keydown", key, true);
    window.addEventListener("pointerdown", down, true);
    return () => { window.removeEventListener("keydown", key, true); window.removeEventListener("pointerdown", down, true); };
  }, [open, keep]);
  return el;
}

// 모든 앱: 설치된 앱을 가나다순 아이콘 목록으로 보여 주는 카드. 누르면 켬. 제목 줄을 끌어 옮기고, 옮긴 자리는 기억함
const SPOT = "baro-allapps-spot"; // 카드 왼쪽 위 자리 [x, y]. 남는 공간에 대한 비율(0~1)이라 화면 크기가 달라도 맞음
const spot = (): [number, number] => {
  try { const v = JSON.parse(localStorage.getItem(SPOT) ?? ""); if (Array.isArray(v) && v.length === 2 && v.every(Number.isFinite)) return v as [number, number]; } catch { /* 처음이거나 깨진 값 */ }
  return [.5, .4];
};
function AllApps({ running, onOpen, onClose }: { running: string[]; onOpen: (path: string) => void; onClose: () => void }) {
  const [list, setList] = useState<Found[] | null>(null);
  const [at, setAt] = useState(spot);
  const grab = useRef<{ dx: number; dy: number } | null>(null);
  const el = useDismiss(true, onClose, ".dk-all");
  useEffect(() => {
    let on = true;
    invoke<Found[]>("apps", { q: "" }).then(v => { if (on) setList(v.filter(a => a.path.endsWith(".app") && !a.name.startsWith(".")).sort((a, b) => a.name.localeCompare(b.name, "ko"))); }).catch(() => { if (on) setList([]); });
    return () => { on = false; };
  }, []);
  const down = (e: ReactPointerEvent<HTMLElement>) => {
    if (e.button !== 0 || (e.target as Element).closest("button")) return;
    const r = el.current!.getBoundingClientRect();
    grab.current = { dx: e.clientX - r.left, dy: e.clientY - r.top };
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const drag = (e: ReactPointerEvent) => {
    const g = grab.current, r = el.current!.getBoundingClientRect();
    if (g) setAt([share(e.clientX - g.dx, r.width, window.innerWidth), share(e.clientY - g.dy, r.height, window.innerHeight)]);
  };
  const drop = () => { if (!grab.current) return; grab.current = null; localStorage.setItem(SPOT, JSON.stringify(at)); };
  const Close = ICONS.plus;
  return createPortal(
    <div ref={el} className="dk-allapps" role="dialog" aria-label="모든 앱" style={{ "--x": at[0], "--y": at[1] } as CSSProperties}>
      <header onPointerDown={down} onPointerMove={drag} onPointerUp={drop} onPointerCancel={drop}>
        <b>모든 앱</b><button aria-label="닫기" onClick={onClose}><Close size={18} strokeWidth={2} /></button>
      </header>
      <div className="dk-allgrid">
        {list?.map(a => <button key={a.path} title={a.name} className={running.includes(a.path) ? "run" : ""} onClick={() => onOpen(a.path)}><AppIcon path={a.path} /><span>{a.name}</span></button>)}
        {list?.length === 0 && <p>앱을 찾지 못했어요</p>}
      </div>
    </div>, document.body);
}
const above = (x: number, y: number, w: number) => ({ left: Math.max(8, Math.min(x, window.innerWidth - w)), bottom: window.innerHeight - y + 6 });

// Dock magnify: 마우스에 가까운 앱일수록 크게 (버튼 자리는 그대로 두고 그림만 키워서 줄이 흔들리지 않음)
const calm = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;
function wave(row: HTMLElement, at: { x: number; y: number } | null) {
  row.querySelectorAll<HTMLElement>(".dk-app").forEach(b => {
    const r = b.getBoundingClientRect(), sameRow = at && Math.abs(at.y - (r.top + r.height / 2)) < r.height * .75;
    b.style.setProperty("--m", sameRow && !calm() ? magnify(Math.abs(at.x - (r.left + r.width / 2))).toFixed(3) : "1");
  });
}

// 활성 창이 아니면 웹뷰가 마우스를 무시해서 :hover가 안 됨 → dockbar.rs가 넘겨 준 위치로 같은 효과를 냄 (.hov)
export function useDockHover() {
  const el = useRef<HTMLElement>(null);
  useEffect(() => {
    let cur: Element | null = null;
    const mark = (b: Element | null) => { if (b === cur) return; cur?.classList.remove("hov"); b?.classList.add("hov"); cur = b; };
    const un = listen<[string, [number, number] | null]>("dock-mouse", ({ payload: [to, at] }) => {
      const nav = el.current, apps = nav?.querySelector<HTMLElement>(".dk-apps");
      if (!nav || to !== getCurrentWindow().label) return;
      const p = at && { x: at[0], y: at[1] };
      if (!p || document.hasFocus()) { mark(null); if (!p && apps) wave(apps, null); return; } // 활성 창이면 원래 :hover로
      const b = document.elementFromPoint(p.x, p.y)?.closest("button") ?? null;
      mark(b && nav.contains(b) ? b : null);
      if (apps) wave(apps, p);
    });
    return () => { un.then(f => f()); };
  }, []);
  return el;
}

// onOpened: 앱을 연 뒤 (독 창은 숨김). onMenu: 메뉴가 열리고 닫힐 때
function AppRow({ onMsg, onOpened, onMenu, picker }: { onMsg: (m: string) => void; onOpened?: () => void; onMenu?: (open: boolean) => void; picker?: boolean }) {
  const [apps, setApps] = useState<DockApp[]>([]);
  const [picking, setPicking] = useState(false);
  const [menu, setMenuState] = useState<Menu | null>(null);
  const [all, setAllState] = useState(false); // 모든 앱 카드
  const setAll = (v: boolean) => { setAllState(v); onMenu?.(v); };
  const [wins, setWins] = useState<Win[] | "perm">([]); // 우클릭한 앱의 창. perm: 손쉬운 사용 권한이 없음
  const setMenu = (m: Menu | null) => { setMenuState(m); setWins([]); onMenu?.(!!m); };
  useEffect(() => {
    if (!menu) return;
    let on = true;
    invoke<Win[]>("dock_windows", { path: menu.path }).then(v => { if (on) setWins(v); }).catch(e => { if (on && String(e).startsWith("PERM:")) setWins("perm"); });
    return () => { on = false; };
  }, [menu]);
  const menuEl = useDismiss(!!menu, () => setMenu(null));
  const load = useCallback(() => invoke<DockApp[]>("dock_apps").then(v => setApps(old => JSON.stringify(old) === JSON.stringify(v) ? old : v)).catch(() => {}), []);
  useEffect(() => {
    load();
    const t = setInterval(load, POLL);
    const un = [listen("dock-changed", load), listen("dock-show", load), listen("dock-hide", () => { setMenuState(null); setAllState(false); })];
    return () => { clearInterval(t); un.forEach(u => u.then(f => f())); };
  }, [load]);

  const pinned = apps.filter(a => a.pinned), others = apps.filter(a => !a.pinned);
  const paths = pinned.map(a => a.path);
  const save = (next: string[]) => invoke("dock_set", { paths: next }).then(load).catch(e => onMsg(`앱 목록을 저장하지 못했어요: ${e}`));
  const toggle = (p: string) => save(paths.includes(p) ? paths.filter(x => x !== p) : [...paths, p]);
  const move = (p: string, by: number) => {
    const next = [...paths], i = next.indexOf(p);
    [next[i], next[i + by]] = [next[i + by], next[i]];
    save(next);
  };
  const open = (path: string) => invoke("dock_open", { path }).then(() => { onOpened?.(); setTimeout(load, 1500); }).catch(e => onMsg(String(e)));
  const quit = (a: DockApp) => invoke("dock_quit", { path: a.path }).then(() => setTimeout(load, 1000)).catch(e => onMsg(String(e)));
  const openWin = (w: Win) => invoke("dock_window_open", { pid: w.pid, index: w.index, title: w.title }).then(() => onOpened?.()).catch(e => onMsg(String(e)));
  const pick = apps.find(a => a.path === menu?.path);
  const at = pick ? paths.indexOf(pick.path) : -1;
  const act = (f: () => void) => () => { setMenu(null); f(); };
  const Plus = ICONS.plus, Grid = ICONS.grid;
  const icon = (a: DockApp) => <button key={a.path} className={`dk-app${a.running ? " run" : ""}${a.exists ? "" : " gone"}`} aria-label={a.badge ? `${a.name}, 알림 ${a.badge}` : a.name} onClick={() => open(a.path)}
    onContextMenu={e => { e.preventDefault(); setMenu({ path: a.path, x: e.clientX, y: e.currentTarget.getBoundingClientRect().top }); }}>
    <AppIcon path={a.path} />{a.badge && <em className="dk-app-badge">{a.badge}</em>}<span>{a.name}{a.exists ? "" : " · 앱 없음"}</span></button>;
  return <>
    <div className="dk-apps" onMouseMove={e => wave(e.currentTarget, { x: e.clientX, y: e.clientY })} onMouseLeave={e => wave(e.currentTarget, null)}>
      {pinned.map(icon)}
      {pinned.length > 0 && others.length > 0 && <i className="dk-sep" />}
      {others.map(icon)}
      <button className={`dk-tab dk-all${all ? " on" : ""}`} aria-label="모든 앱" aria-expanded={all} onClick={() => setAll(!all)}><Grid size={20} strokeWidth={2} /><span>모든 앱</span></button>
      {picker && <button className="dk-tab dk-app-add" aria-label="앱 넣기" onClick={() => setPicking(true)}><Plus size={20} strokeWidth={2} /><span>앱 넣기·빼기</span></button>}
    </div>
    {all && <AllApps running={apps.filter(a => a.running).map(a => a.path)} onOpen={p => { setAll(false); open(p); }} onClose={() => setAll(false)} />}
    {picking && <AppPicker picked={paths} onToggle={toggle} onClose={() => setPicking(false)} />}
    {menu && pick && createPortal(
      <div ref={menuEl} className="dk-copy-menu" style={above(menu.x, menu.y, wins.length ? 330 : 190)} onContextMenu={e => e.preventDefault()}>
        {pick.running && wins === "perm" && <button onClick={act(() => { invoke("open_settings", { kind: "accessibility" }).then(() => onOpened?.()); })}>창 목록을 보려면 권한 켜기</button>}
        {wins !== "perm" && wins.length > 0 && <div className="dk-wins">
          {wins.map(w => <button key={`${w.pid}-${w.index}`} title={w.title} onClick={act(() => openWin(w))}><span>{w.title || "제목 없는 창"}</span>{w.minimized && <i>최소화됨</i>}</button>)}
        </div>}
        {at >= 0 && <button disabled={at === 0} onClick={act(() => move(pick.path, -1))}>왼쪽으로</button>}
        {at >= 0 && <button disabled={at === paths.length - 1} onClick={act(() => move(pick.path, 1))}>오른쪽으로</button>}
        <button onClick={act(() => toggle(pick.path))}>{at >= 0 ? "줄에서 빼기" : "줄에 고정"}</button>
        {pick.running && !isFinder(pick.path) && <button onClick={act(() => quit(pick))}>종료</button>}
      </div>, document.body)}
  </>;
}

// 바탕화면 아래 줄: 앱 + macOS Dock 대신 쓰기
export function DockApps({ onMsg }: { onMsg: (m: string) => void }) {
  const [on, setOn] = useState(false);
  const [ask, setAsk] = useState<{ x: number; y: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const askEl = useDismiss(!!ask, () => setAsk(null));
  useEffect(() => {
    const load = () => invoke<boolean>("dock_mode").then(setOn).catch(() => {});
    load();
    const un = listen("dock-changed", load);
    return () => { un.then(f => f()); };
  }, []);
  const set = async () => {
    setBusy(true);
    try { await invoke("dock_mode_set", { on: !on }); setOn(!on); setAsk(null); onMsg(on ? "macOS Dock을 원래대로 돌렸어요" : "이제 마우스를 화면 맨 아래로 내리면 Baro 독이 나와요"); }
    catch (e) { onMsg(`바꾸지 못했어요: ${e}`); }
    setBusy(false);
  };
  const Svg = ICONS.bottom;
  return <>
    <span className="dk-sep" />
    <AppRow onMsg={onMsg} picker />
    <button className={`dk-tab${on ? " on" : ""}`} aria-label="macOS Dock 대신 쓰기" onClick={e => { const r = e.currentTarget.getBoundingClientRect(); setAsk({ x: r.left - 120, y: r.top }); }}>
      <Svg size={20} strokeWidth={2} /><span>{on ? "Baro 독 켜짐" : "macOS Dock 대신 쓰기"}</span></button>
    {ask && createPortal(
      <div ref={askEl} className="dk-copy-menu dk-dockask" style={above(ask.x, ask.y, 320)}>
        <b>{on ? "macOS Dock으로 돌아갈까요?" : "macOS Dock 대신 Baro 독을 쓸까요?"}</b>
        <p>{on ? "Baro 독은 바탕화면에만 남고, macOS Dock 설정을 원래대로 되돌려요."
          : "macOS Dock은 안 나오게 숨기고, 마우스를 화면 맨 아래로 내리면 어느 앱에서든 Baro 독이 나와요. 여기서 언제든 되돌릴 수 있어요. Baro가 꺼져 있을 때는 ⌥⌘D를 누르면 macOS Dock이 나와요."}</p>
        <div><button className="dk-btn" onClick={() => setAsk(null)}>취소</button><button className="dk-btn primary" disabled={busy} onClick={set}>{on ? "되돌리기" : "Baro 독 쓰기"}</button></div>
      </div>, document.body)}
  </>;
}

// 독의 첫 버튼: 누르면 바탕화면 기능이 배경판 없이 아치로 떠오르고, 스크롤·끌기·←→로 돌림. 맨 위 칩 = 고른 것, 그 아래 = 이름
const SIDE = 3;        // 맨 위 칩 양옆에 보이는 수 (멀수록 작고 흐리게, 나머지는 돌리면 나옴)
const STEP = 21;       // 칩 사이 각도
const DRAG = 55;       // 끌어서 한 칸 돌리는 거리(px)
const DIAL_HALF = 168; // 아치 폭의 절반 (화면 끝에서 잘리지 않게 옮길 때 씀)
const NOTCH = 40;      // 한 칸 돌리는 데 필요한 스크롤 양(px)
const CHIPS = [
  ...SCREENS.map(v => ({ id: v.id as string, icon: v.icon, label: v.label, panel: `screen:${v.id}` as string | undefined, action: "" })),
  ...DOCK.map(b => ({ id: b.action, icon: b.icon, label: b.label, panel: b.panel as string | undefined, action: b.action })),
];
function BaroMenu({ go, onOpen }: { go: (cmd: string, args: Record<string, unknown>) => void; onOpen: (open: boolean) => void }) {
  const [shift, setShift] = useState<number | null>(null); // null: 닫힘. 숫자: 화면 안에 들어오게 옆으로 옮긴 거리
  const [pos, setPos] = useState(0); // 돌린 칸 수
  const [over, setOver] = useState<number | null>(null); // 마우스를 올린 칩
  const wheel = useRef({ sum: 0, at: 0 });
  const open = shift !== null, n = CHIPS.length, top = topChip(pos, n), shown = CHIPS[over ?? top];
  const set = (v: number | null) => { setShift(v); setPos(0); setOver(null); wheel.current = { sum: 0, at: 0 }; onOpen(v !== null); };
  const el = useDismiss(open, () => set(null));
  useEffect(() => { const un = listen("dock-hide", () => setShift(null)); return () => { un.then(f => f()); }; }, []);
  const toggle = () => {
    if (open) return set(null);
    const r = el.current!.getBoundingClientRect(), x = r.left + r.width / 2;
    set(Math.max(DIAL_HALF, Math.min(x, window.innerWidth - DIAL_HALF)) - x);
  };
  const run = (c: typeof CHIPS[number]) => { set(null); if (c.panel) go("open_panel", { panel: c.panel }); else go("open_launcher", { action: c.action }); };
  const turn = (d: number) => { setOver(null); setPos(p => p + d); };
  const onWheel = (e: WheelEvent) => {
    const w = wheel.current, d = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
    if (e.timeStamp - w.at > 250 || Math.sign(d) !== Math.sign(w.sum)) w.sum = 0;
    w.at = e.timeStamp; w.sum += d;
    if (Math.abs(w.sum) >= NOTCH) { w.sum = 0; turn(Math.sign(d)); }
  };
  const drag = useRef<{ x: number; pos: number; moved: boolean } | null>(null);
  const grab = (e: ReactPointerEvent) => { drag.current = { x: e.clientX, pos, moved: false }; };
  const pull = (e: ReactPointerEvent) => {
    const g = drag.current;
    if (!g || !e.buttons) return;
    const d = Math.round((g.x - e.clientX) / DRAG);
    if (Math.abs(e.clientX - g.x) > 6) g.moved = true;
    if (g.pos + d !== pos) { wheel.current.at = e.timeStamp; setOver(null); setPos(g.pos + d); }
  };
  const latest = useRef({ turn, run, top }); latest.current = { turn, run, top };
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => {
      const l = latest.current;
      if (e.key === "ArrowRight" || e.key === "ArrowDown") l.turn(1);
      else if (e.key === "ArrowLeft" || e.key === "ArrowUp") l.turn(-1);
      else if (e.key === "Enter") l.run(CHIPS[l.top]);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [open]);
  const Main = open ? ICONS.plus : ICONS.home; // 열리면 +를 45도 돌려 ✕로
  return <div ref={el} className="dk-baro">
    {open && <div className="dk-dial" role="menu" aria-label="Baro 기능" style={{ marginLeft: shift }} onWheel={onWheel}
      onPointerDown={grab} onPointerMove={pull} onClickCapture={e => { if (drag.current?.moved) e.stopPropagation(); }}>
      {CHIPS.map((c, i) => {
        const Svg = ICONS[c.icon], d = turnTo(top, i, n) - top, far = Math.abs(d), out = far > SIDE, near = Math.min(far, SIDE);
        return <button key={c.id} role="menuitem" aria-label={c.label} aria-hidden={out} tabIndex={out ? -1 : 0} className={`dk-chip${far === 0 ? " top" : ""}${out ? " out" : ""}`}
          style={{ "--a": `${d * STEP}deg`, "--s": (1.12 - near * .13).toFixed(2), "--o": out ? 0 : 1 - near * .13, zIndex: SIDE + 1 - near } as CSSProperties}
          onMouseMove={e => { if (e.timeStamp - wheel.current.at > 400) setOver(i); }} onMouseLeave={() => setOver(null)}
          onClick={() => run(c)}><Svg size={20} strokeWidth={1.8} /></button>;
      })}
      <button className="dk-dial-name" tabIndex={-1} aria-live="polite" onClick={() => run(CHIPS[top])}>{shown.label}</button>
    </div>}
    <button className={`dk-round${open ? " on" : ""}`} aria-label="Baro 기능" aria-expanded={open} onClick={toggle}><Main size={20} strokeWidth={2} />{!open && <span>Baro</span>}</button>
  </div>;
}

// 어디서나 나오는 독 창 ("dock" 창). 나오고 숨는 때는 dockbar.rs가 마우스 위치로 정함
export function FloatDock() {
  const bar = useDockHover();
  const [n, setN] = useState(0); // 나올 때마다 올라오는 움직임을 다시
  const [msg, setMsg] = useState("");
  useEffect(() => { const un = listen("dock-show", () => { setMsg(""); setN(v => v + 1); }); return () => { un.then(f => f()); }; }, []);
  const hide = (opened: boolean) => invoke("dock_hide", { opened });
  const go = (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args).then(() => hide(true)).catch(e => setMsg(String(e)));
  const Search = ICONS.search, Trash = ICONS.trash;
  return <div className="dk-float" onMouseDown={e => { if (e.target === e.currentTarget) hide(false); }}>
    {msg && <div className="dk-float-msg">{msg}</div>}
    <nav ref={bar} key={n} className="dk-dock dk-glass">
      <BaroMenu go={go} onOpen={on => invoke("dock_hold", { on })} />
      <button className="dk-tab" aria-label="검색" onClick={() => go("open_launcher", { action: "baro" })}><Search size={20} strokeWidth={2} /><span>검색</span></button>
      <span className="dk-sep" />
      <AppRow onMsg={setMsg} onOpened={() => hide(true)} onMenu={on => invoke("dock_hold", { on })} />
      <span className="dk-sep" />
      <button className="dk-tab" aria-label="휴지통" onClick={() => go("dock_trash")}><Trash size={20} strokeWidth={2} /><span>휴지통</span></button>
    </nav>
  </div>;
}
