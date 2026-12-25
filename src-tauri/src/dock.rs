// 바탕화면 아래 줄에 넣은 앱: ["/Applications/….app", ...]을 data_dir/dock.json에 저장 (화면에 보이는 순서 그대로)
// 어디서나 나오는 독 창과 macOS Dock 숨기기는 dockbar.rs
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

fn file(dir: &Path) -> PathBuf { dir.join("dock.json") }

fn load(dir: &Path) -> Vec<String> {
    match std::fs::read(file(dir)) {
        Ok(b) => crate::log::warn("독 앱 목록 읽기", serde_json::from_slice(&b)).unwrap_or_default(),
        Err(_) => vec![], // 아직 파일이 없으면 빈 목록
    }
}

// 임시 파일에 쓴 뒤 바꿔치기 (쓰다 꺼져도 기존 파일이 깨지지 않게)
fn save(dir: &Path, list: &[String]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("dock.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file(dir)).map_err(|e| e.to_string())
}

// 앱(.app 절대 경로)만, 같은 앱은 한 번만 (순서 유지)
fn clean(list: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    list.into_iter().filter(|p| is_app(p) && seen.insert(p.clone())).collect()
}

fn is_app(p: &str) -> bool { p.starts_with('/') && p.ends_with(".app") }

// 켜진 앱의 경로와 비교할 수 있게: 심볼릭 링크(Safari 등)를 풀고 한글은 합친 꼴로
fn key(p: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    std::fs::canonicalize(p).map(|r| r.to_string_lossy().into_owned()).unwrap_or_else(|_| p.trim_end_matches('/').to_string()).nfc().collect()
}

// 켜진 앱: Dock에 나오는 일반 앱만 (메뉴 막대 앱·백그라운드 제외). (앱 경로, 이름), 켠 순서대로
#[cfg(target_os = "macos")]
fn running() -> Vec<(String, String)> {
    use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
    NSWorkspace::sharedWorkspace().runningApplications().iter()
        .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular && a.processIdentifier() != std::process::id() as i32) // Baro 자신은 뺌
        .filter_map(|a| Some((a.bundleURL()?.path()?.to_string(), a.localizedName().map(|n| n.to_string()).unwrap_or_default())))
        .filter(|(p, _)| is_app(p)).collect()
}
#[cfg(not(target_os = "macos"))]
fn running() -> Vec<(String, String)> { vec![] }

// macOS Dock에 붙은 알림 숫자: (앱 경로 key, 글). 권한이 없으면 빈 목록
#[cfg(target_os = "macos")]
fn badges() -> Vec<(String, String)> {
    if !crate::system::ax_trusted() { return vec![]; }
    let id = objc2_foundation::NSString::from_str("com.apple.dock");
    let dock = objc2_app_kit::NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).iter().next().map(|a| a.processIdentifier());
    dock.map(crate::ax::badges).unwrap_or_default().into_iter().map(|(p, b)| (key(&p), b)).collect()
}
#[cfg(not(target_os = "macos"))]
fn badges() -> Vec<(String, String)> { vec![] }

#[cfg(target_os = "macos")]
fn pids(path: &str) -> Vec<i32> {
    let k = key(path);
    objc2_app_kit::NSWorkspace::sharedWorkspace().runningApplications().iter()
        .filter(|a| a.bundleURL().and_then(|u| u.path()).is_some_and(|p| key(&p.to_string()) == k)).map(|a| a.processIdentifier()).collect()
}

// 앱의 창 목록 (우클릭 메뉴용). pid는 같은 앱이 여러 개 켜졌을 때 구분용
#[derive(serde::Serialize)]
pub struct DockWin { pid: i32, index: usize, title: String, minimized: bool }

#[tauri::command]
pub async fn dock_windows(path: String) -> Result<Vec<DockWin>, String> {
    crate::system::need_ax()?;
    #[cfg(target_os = "macos")]
    return Ok(pids(&path).into_iter().flat_map(|pid| crate::ax::windows(pid).into_iter()
        .map(move |w| DockWin { pid, index: w.index, title: w.title, minimized: w.minimized })).collect());
    #[cfg(not(target_os = "macos"))]
    { let _ = path; Ok(vec![]) }
}

#[tauri::command]
pub async fn dock_window_open(pid: i32, index: usize, title: String, app: AppHandle) -> Result<(), String> {
    crate::system::need_ax()?;
    #[cfg(target_os = "macos")]
    return crate::ax::focus(pid, index, &title, crate::dockbar::here(&app));
    #[cfg(not(target_os = "macos"))]
    { let _ = (pid, index, title, app); Ok(()) }
}

#[derive(serde::Serialize)]
pub struct DockApp { path: String, name: String, exists: bool, running: bool, pinned: bool, badge: String }

// 넣어 둔 앱(순서 그대로) 뒤에, 넣지 않았지만 켜져 있는 앱
#[tauri::command]
pub async fn dock_apps(app: AppHandle) -> Vec<DockApp> {
    let on: Vec<(String, String, String)> = running().into_iter().map(|(p, n)| (key(&p), p, n)).collect();
    let badges = badges();
    let badge = |k: &str| badges.iter().find(|(p, _)| p == k).map(|(_, b)| b.clone()).unwrap_or_default();
    let st = app.state::<crate::AppState>();
    let known = st.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut seen = HashSet::new();
    let mut out: Vec<DockApp> = load(&crate::data_dir(&app)).into_iter().map(|path| {
        let k = key(&path);
        let name = known.iter().find(|a| a.path == path).map(|a| a.name.clone())
            .unwrap_or_else(|| Path::new(&path).file_stem().unwrap_or_default().to_string_lossy().into_owned());
        let running = on.iter().any(|(o, _, _)| *o == k);
        let badge = badge(&k);
        seen.insert(k);
        DockApp { exists: Path::new(&path).exists(), running, pinned: true, badge, name, path }
    }).collect();
    out.extend(on.into_iter().filter(|(k, _, _)| seen.insert(k.clone())).map(|(k, path, name)| DockApp { path, name, exists: true, running: true, pinned: false, badge: badge(&k) }));
    out
}

// 앱에 종료를 부탁함 (⌘Q와 같음. 저장하지 않은 문서가 있으면 그 앱이 물어봄)
#[tauri::command]
pub async fn dock_quit(path: String) {
    #[cfg(target_os = "macos")]
    {
        let k = key(&path);
        for a in objc2_app_kit::NSWorkspace::sharedWorkspace().runningApplications().iter() {
            if a.bundleURL().and_then(|u| u.path()).is_some_and(|p| key(&p.to_string()) == k) { a.terminate(); }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = path;
}

// 휴지통을 Finder로 열기 (비우기는 Finder에서)
#[tauri::command]
pub async fn dock_trash(app: AppHandle) -> Result<(), String> {
    let area = crate::dockbar::here(&app);
    open::that_detached(app.path().home_dir().map_err(|e| e.to_string())?.join(".Trash")).map_err(|e| e.to_string())?;
    follow("/System/Library/CoreServices/Finder.app".into(), area);
    Ok(())
}

#[tauri::command]
pub fn dock_set(paths: Vec<String>, app: AppHandle) -> Result<(), String> {
    save(&crate::data_dir(&app), &clean(paths)).inspect_err(|e| crate::log::write(&format!("실패 독 앱 목록 저장: {e}")))?;
    let _ = app.emit("dock-changed", ()); // 다른 모니터의 바탕화면도 같이
    Ok(())
}

// launch와 달리 런처를 닫거나 이전 앱으로 포커스를 돌려주지 않음 (방금 연 앱이 뒤로 가지 않게)
// 모니터가 여러 대면 누른 화면에 창이 나오게 함: 이미 창이 있으면 가져오고, 없으면 연 뒤에 옮김
#[tauri::command]
pub async fn dock_open(path: String, app: AppHandle) -> Result<(), String> {
    if !is_app(&path) || !Path::new(&path).exists() { return Err("앱을 찾을 수 없어요. 옮겼거나 지운 것 같아요".into()); }
    let area = crate::dockbar::here(&app);
    #[cfg(target_os = "macos")]
    if let Some(a) = area {
        if crate::system::ax_trusted() && others(&path).into_iter().any(|pid| crate::ax::bring(pid, a)) { return Ok(()); }
    }
    open::that_detached(&path).map_err(|e| e.to_string())?;
    follow(path, area);
    Ok(())
}

// Baro 자신의 창(바탕화면·독)은 옮기지 않음
#[cfg(target_os = "macos")]
fn others(path: &str) -> Vec<i32> { pids(path).into_iter().filter(|p| *p != std::process::id() as i32).collect() }

// 방금 연 앱의 창이 뜨기를 기다렸다가 area 화면으로 옮김 (켜지는 데 오래 걸리는 앱은 15초까지만)
fn follow(path: String, area: Option<(f64, f64, f64, f64)>) {
    #[cfg(target_os = "macos")]
    if let Some(a) = area.filter(|_| crate::system::ax_trusted()) {
        std::thread::spawn(move || {
            let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
            for _ in 0..100 {
                wait(150);
                if !others(&path).into_iter().any(|pid| crate::ax::settle(pid, a)) { continue; }
                // 창을 띄운 직후 예전 자리로 되돌리는 앱이 있어 한 번 더 맞춤
                wait(500);
                for pid in others(&path) { crate::ax::settle(pid, a); }
                return;
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (path, area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_keeps_order_and_drops_duplicates_and_non_apps() {
        let v = ["/A/B.app", "/A/C.app", "/A/B.app", "relative.app", "/A/run.sh"].map(String::from).to_vec();
        assert_eq!(clean(v), ["/A/B.app", "/A/C.app"]);
    }

    #[test]
    fn save_then_load_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("baro-dock-{}", std::process::id()));
        assert!(load(&dir).is_empty());
        save(&dir, &["/A/카카오톡.app".to_string()]).unwrap();
        assert_eq!(load(&dir), ["/A/카카오톡.app"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
