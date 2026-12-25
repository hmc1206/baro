// 어디서나 나오는 Baro 독: 켜 두면 마우스를 화면 맨 아래로 내렸을 때 "dock" 창이 앱 창 위로 나옴 (전체 화면 앱 포함)
// 켤 때 macOS Dock을 안 나오게 숨기고, 끌 때 원래 값으로 되돌림. 켜짐과 원래 값은 data_dir/dock-mode.json에 저장
// 앱 목록·열기·종료는 dock.rs
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use tauri::{AppHandle, Emitter, Manager, LogicalPosition, LogicalSize, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "dock";
// 독 창은 모니터 전체 크기 (모든 앱 카드를 어디로든 옮길 수 있게). 줄 밖에서는 클릭이 아래 앱으로 지나감
const ZONE: f64 = 130.0;   // 마우스가 이 안에 있으면 계속 보임 (앱이 많아 두 줄이어도)
const TICK: u64 = 100;     // 마우스 위치 확인 간격(ms)
const FRAME: u64 = 16;     // 줄 위에 있을 때 마우스 위치를 화면에 넘기는 간격(ms)
const NEVER: f64 = 1000.0; // macOS Dock이 나오기까지 기다리는 시간(초) = 사실상 안 나옴

static HOLD: AtomicBool = AtomicBool::new(false);  // 메뉴나 모든 앱 목록이 열려 있음 → 창 전체를 영역으로
static CLOSE: AtomicBool = AtomicBool::new(false); // 앱을 열었거나 빈 곳을 누름 → 바로 숨김
static OPENED: AtomicBool = AtomicBool::new(false); // 다른 앱·창으로 넘어감 → 이전 앱으로 돌아가지 않음

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Mode { on: bool, #[serde(default)] autohide: Option<String>, #[serde(default)] delay: Option<String> }

fn file(dir: &Path) -> PathBuf { dir.join("dock-mode.json") }
fn load(dir: &Path) -> Mode { std::fs::read(file(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(dir: &Path, m: &Mode) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(file(dir), serde_json::to_vec(m).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
pub fn is_on(dir: &Path) -> bool { load(dir).on }

// ── macOS Dock 설정 (com.apple.dock의 autohide, autohide-delay 두 값만) ──
fn read_pref(key: &str) -> Option<String> {
    let o = Command::new("defaults").args(["read", "com.apple.dock", key]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
fn run(args: &[&str]) -> Result<(), String> {
    let o = Command::new("defaults").args(args).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}
// 원래 값이 없었으면 지우고, 있었으면 그 값으로
fn restore_args<'a>(key: &'a str, kind: &'a str, old: Option<&'a str>) -> Vec<&'a str> {
    match old { Some(v) => vec!["write", "com.apple.dock", key, kind, v], None => vec!["delete", "com.apple.dock", key] }
}
fn restart_dock() { let _ = Command::new("killall").arg("Dock").status(); } // Dock은 macOS가 바로 다시 띄움

#[tauri::command]
pub fn dock_mode(app: AppHandle) -> bool { is_on(&crate::data_dir(&app)) }

#[tauri::command]
pub async fn dock_mode_set(on: bool, app: AppHandle) -> Result<(), String> {
    let dir = crate::data_dir(&app);
    let old = load(&dir);
    if on == old.on { return Ok(()); }
    if on {
        // 원래 값을 먼저 저장해야 중간에 꺼져도 되돌릴 수 있음
        save(&dir, &Mode { on: true, autohide: read_pref("autohide"), delay: read_pref("autohide-delay") })?;
        run(&["write", "com.apple.dock", "autohide", "-bool", "true"])?;
        run(&["write", "com.apple.dock", "autohide-delay", "-float", &NEVER.to_string()])?;
        restart_dock();
        open(&app)?;
    } else {
        let yes = old.autohide.as_deref().map(|v| if v == "1" { "true" } else { "false" });
        run(&restore_args("autohide", "-bool", yes))?;
        run(&restore_args("autohide-delay", "-float", old.delay.as_deref()))?;
        restart_dock();
        save(&dir, &Mode::default())?;
        if let Some(w) = app.get_webview_window(LABEL) { let _ = w.destroy(); }
    }
    let _ = app.emit("dock-changed", ());
    Ok(())
}

#[tauri::command]
pub fn dock_hold(on: bool) { HOLD.store(on, SeqCst); }
// opened: 다른 앱이나 Baro 창으로 넘어감 (이전 앱으로 돌아가지 않음)
#[tauri::command]
pub fn dock_hide(opened: bool) { if opened { OPENED.store(true, SeqCst); } CLOSE.store(true, SeqCst); }
// 보일지 말지만 정하는 순수 상태. 맨 아래에 두 번 연속 있으면 나오고, 영역 밖에 세 번 연속 있으면 숨음
#[derive(Default)]
struct Edge { near: u8, away: u8, shown: bool, wait_leave: bool }
impl Edge {
    fn step(&mut self, at_edge: bool, in_zone: bool, close: bool) -> Option<bool> {
        if self.shown {
            self.away = if in_zone { 0 } else { self.away + 1 };
            if !close && self.away < 3 { return None; }
            // 눌러서 숨긴 뒤에는 마우스가 맨 아래를 벗어나야 다시 나옴
            *self = Edge { wait_leave: at_edge, ..Default::default() };
            return Some(false);
        }
        if !at_edge { self.near = 0; self.wait_leave = false; return None; }
        if self.wait_leave { return None; }
        self.near += 1;
        if self.near < 2 { return None; }
        *self = Edge { shown: true, ..Default::default() };
        Some(true)
    }
}

// 모니터: 포인트 단위 x, y, w, h
type Screen = (f64, f64, f64, f64);
fn screens(app: &AppHandle) -> Vec<Screen> {
    app.available_monitors().unwrap_or_default().iter().map(|m| {
        let s = m.scale_factor();
        (m.position().x as f64 / s, m.position().y as f64 / s, m.size().width as f64 / s, m.size().height as f64 / s)
    }).collect()
}
fn at(v: &[Screen], x: f64, y: f64) -> Option<Screen> {
    v.iter().copied().find(|s| x >= s.0 && x < s.0 + s.2 && y >= s.1 && y <= s.1 + s.3)
}

// 마우스가 있는 모니터에서 메뉴 막대를 뺀 자리. 모니터가 한 대면 옮길 일이 없으므로 None
pub fn here(app: &AppHandle) -> Option<Screen> {
    let all = app.available_monitors().ok()?;
    if all.len() < 2 { return None; }
    let (x, y) = cursor()?;
    let i = screens(app).iter().position(|s| at(&[*s], x, y).is_some())?;
    let (a, k) = (all.get(i)?.work_area(), all[i].scale_factor());
    Some((a.position.x as f64 / k, a.position.y as f64 / k, a.size.width as f64 / k, a.size.height as f64 / k))
}

#[cfg(target_os = "macos")]
fn cursor() -> Option<(f64, f64)> {
    use objc2_core_graphics::CGEvent;
    let e = CGEvent::new(None)?;
    let p = CGEvent::location(Some(&e));
    Some((p.x, p.y))
}
#[cfg(not(target_os = "macos"))]
fn cursor() -> Option<(f64, f64)> { None }

#[cfg(target_os = "macos")]
fn front_pid() -> Option<i32> { objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| a.processIdentifier()) }
#[cfg(not(target_os = "macos"))]
fn front_pid() -> Option<i32> { None }

// 포커스를 가져오지 않고 보이기·숨기기 (쓰던 앱에 계속 글을 칠 수 있게)
#[cfg(target_os = "macos")]
fn order(w: &tauri::WebviewWindow, show: bool) {
    use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior as B};
    let Ok(ptr) = w.ns_window() else { return };
    let ptr = ptr as usize;
    let _ = w.run_on_main_thread(move || {
        // SAFETY: Tauri가 돌려준 살아 있는 NSWindow 포인터를 메인 스레드에서만 사용
        let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        if !show { ns.orderOut(None); return; }
        ns.setCollectionBehavior(B::CanJoinAllSpaces | B::Stationary | B::IgnoresCycle | B::FullScreenAuxiliary);
        ns.setLevel(objc2_core_graphics::kCGDockWindowLevel as isize + 1); // macOS Dock 바로 위
        ns.orderFrontRegardless();
    });
}
#[cfg(not(target_os = "macos"))]
fn order(w: &tauri::WebviewWindow, show: bool) { let _ = if show { w.show() } else { w.hide() }; }

// 마우스 밑이 Baro 바탕화면이면 true (이미 같은 줄이 보이므로 독을 겹쳐 띄우지 않음)
#[cfg(target_os = "macos")]
fn on_desktop(app: &AppHandle, x: f64, y: f64, main_h: f64) -> bool {
    use objc2_app_kit::NSWindow;
    use objc2_core_foundation::CGPoint;
    let ptrs: Vec<usize> = app.webview_windows().iter().filter(|(l, _)| crate::desktop::is_desktop(l))
        .filter_map(|(_, w)| w.ns_window().ok().map(|p| p as usize)).collect();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = app.run_on_main_thread(move || {
        let Some(mtm) = objc2::MainThreadMarker::new() else { return };
        // Cocoa 좌표는 주 모니터 왼쪽 아래가 0 (4 = 맨 끝 경계를 피해 살짝 위)
        let n = NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(CGPoint { x, y: main_h - y + 4.0 }, 0, mtm);
        // SAFETY: Tauri가 돌려준 살아 있는 NSWindow 포인터를 메인 스레드에서만 사용
        let _ = tx.send(ptrs.iter().any(|p| unsafe { &*(*p as *const NSWindow) }.windowNumber() == n));
    });
    rx.recv_timeout(std::time::Duration::from_millis(300)).unwrap_or(false)
}
#[cfg(not(target_os = "macos"))]
fn on_desktop(_: &AppHandle, _: f64, _: f64, _: f64) -> bool { false }

pub fn open(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(LABEL).is_some() { return Ok(()); }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Baro 독").decorations(false).transparent(true).shadow(false).resizable(false)
        .skip_taskbar(true).focused(false).visible(false).accept_first_mouse(true)
        .build().map_err(|e| e.to_string())?;
    let app = app.clone();
    std::thread::spawn(move || watch(app));
    Ok(())
}

// 그 모니터에 있는 바탕화면 창의 이름과 왼쪽 위 위치
fn desktop_at(app: &AppHandle, s: Screen) -> Option<(String, f64, f64)> {
    app.webview_windows().into_iter().filter(|(l, _)| crate::desktop::is_desktop(l)).find_map(|(l, w)| {
        let (p, k) = (w.outer_position().ok()?, w.scale_factor().ok()?);
        let (x, y) = (p.x as f64 / k, p.y as f64 / k);
        ((x - s.0).abs() < 2.0 && (y - s.1).abs() < 2.0).then_some((l, x, y))
    })
}

// 창이 닫히면(모드 끄기) 끝
fn watch(app: AppHandle) {
    let (mut edge, mut list, mut n, mut ours) = (Edge::default(), screens(&app), 0u32, false);
    let mut on: Option<Screen> = None; // 지금 독이 나와 있는 모니터
    // 활성 창이 아니면 웹뷰가 마우스 움직임을 무시함 → 줄 위의 마우스 위치를 직접 넘겨 확대·이름 펼침에 씀 (DockApps.tsx useDockHover)
    // 창 안 좌표로 바꿔 넘김: 웹뷰의 screenX·screenY는 창을 옮긴 뒤 틀린 값이 나옴
    let mut over: Option<(String, f64, f64)> = None; // 마우스가 올라가 있는 줄의 창 이름과 왼쪽 위 위치
    let mut last = (0.0, 0.0);
    let mut through = false; // 클릭이 독 창을 지나가는 중
    loop {
        for _ in 0..(if over.is_some() { TICK / FRAME } else { 1 }) {
            std::thread::sleep(std::time::Duration::from_millis(if over.is_some() { FRAME } else { TICK }));
            if let (Some((label, ox, oy)), Some(c)) = (&over, cursor()) {
                if c != last { last = c; let _ = app.emit("dock-mouse", (label, Some((c.0 - ox, c.1 - oy)))); }
            }
        }
        let Some(w) = app.get_webview_window(LABEL) else { return };
        n = n.wrapping_add(1);
        if n % 30 == 0 { list = screens(&app); } // 모니터 연결·해상도 변경
        let Some((x, y)) = cursor() else { continue };
        let here = at(&list, x, y);
        let main_h = list.iter().find(|s| s.0 == 0.0 && s.1 == 0.0).map_or(0.0, |s| s.3);
        let next = if let Some(s) = on { Some((LABEL.to_string(), s.0, s.1)) }
            else if here.is_some_and(|s| y >= s.1 + s.3 - ZONE) && on_desktop(&app, x, y, main_h) { here.and_then(|s| desktop_at(&app, s)) } else { None };
        if next != over {
            if let Some((label, ..)) = &over { let _ = app.emit("dock-mouse", (label, None::<(f64, f64)>)); }
            (over, last) = (next, (0.0, 0.0));
        }
        let at_edge = here.is_some_and(|s| y >= s.1 + s.3 - 2.0);
        let depth = if HOLD.load(SeqCst) { f64::INFINITY } else { ZONE };
        let in_zone = on.is_some() && here == on && here.is_some_and(|s| y >= s.1 + s.3 - depth);
        if on.is_some() && through == in_zone { through = !in_zone; let _ = w.set_ignore_cursor_events(through); }
        match edge.step(at_edge, in_zone, CLOSE.swap(false, SeqCst)) {
            Some(true) => {
                let Some(s) = here else { continue };
                if on_desktop(&app, x, y, main_h) { edge = Edge { wait_leave: true, ..Default::default() }; continue; }
                on = here;
                HOLD.store(false, SeqCst);
                OPENED.store(false, SeqCst);
                // 포인트 단위로 줘야 함: 물리 픽셀은 창이 지금 있는 모니터의 배율로 환산돼, 배율이 다른 모니터로 갈 때 어긋남
                let _ = w.set_size(LogicalSize::new(s.2, s.3));
                let _ = w.set_position(LogicalPosition::new(s.0, s.1));
                through = false;
                let _ = w.set_ignore_cursor_events(false);
                ours = front_pid() == Some(std::process::id() as i32);
                let _ = app.emit_to(LABEL, "dock-show", ());
                order(&w, true);
                if !ours { crate::remember_front(&app); }
            }
            Some(false) => {
                on = None;
                order(&w, false);
                let _ = app.emit_to(LABEL, "dock-hide", ());
                // 독을 눌러 Baro가 앞에 온 채로 끝났으면(메뉴·종료 등) 쓰던 앱으로 돌려줌
                if !ours && !OPENED.load(SeqCst) && front_pid() == Some(std::process::id() as i32) {
                    let b = app.state::<crate::AppState>().prev_bundle.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                    if let Some(b) = b { crate::system::activate(&b); }
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_after_dwell_and_hides_after_leaving() {
        let mut e = Edge::default();
        assert_eq!(e.step(true, false, false), None); // 스쳐 지나감
        assert_eq!(e.step(false, false, false), None);
        assert_eq!(e.step(true, false, false), None);
        assert_eq!(e.step(true, false, false), Some(true));
        assert_eq!(e.step(false, true, false), None); // 독 위
        assert_eq!(e.step(false, false, false), None);
        assert_eq!(e.step(false, true, false), None); // 돌아오면 다시 셈
        assert_eq!([e.step(false, false, false), e.step(false, false, false), e.step(false, false, false)], [None, None, Some(false)]);
    }

    #[test]
    fn after_click_it_stays_hidden_until_cursor_leaves_edge() {
        let mut e = Edge { shown: true, ..Default::default() };
        assert_eq!(e.step(true, true, true), Some(false));
        for _ in 0..5 { assert_eq!(e.step(true, false, false), None); }
        e.step(false, false, false);
        e.step(true, false, false);
        assert_eq!(e.step(true, false, false), Some(true));
    }

    #[test]
    fn finds_screen_including_bottom_edge() {
        let v = [(0.0, 0.0, 1800.0, 1169.0), (1800.0, 100.0, 1920.0, 1080.0)];
        assert_eq!(at(&v, 900.0, 1169.0), Some(v[0]));
        assert_eq!(at(&v, 1900.0, 1179.5), Some(v[1]));
        assert_eq!(at(&v, 1900.0, 50.0), None);
    }

    #[test]
    fn restores_or_deletes_pref() {
        assert_eq!(restore_args("autohide", "-bool", Some("true")), ["write", "com.apple.dock", "autohide", "-bool", "true"]);
        assert_eq!(restore_args("autohide-delay", "-float", None), ["delete", "com.apple.dock", "autohide-delay"]);
    }
}
