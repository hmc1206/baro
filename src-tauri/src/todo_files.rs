// 할 일에 연결한 로컬 파일: { "<할 일 id>": ["/절대/경로", ...] }을 data_dir/todo-files.json에 저장
// 파일은 복사·업로드하지 않고 경로만 이 Mac에 기억함 (노션에는 아무것도 보내지 않음)
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

type Map = HashMap<String, Vec<String>>;

fn file(dir: &Path) -> PathBuf { dir.join("todo-files.json") }

fn load(dir: &Path) -> Map {
    match std::fs::read(file(dir)) {
        Ok(b) => crate::log::warn("할 일 파일 연결 읽기", serde_json::from_slice(&b)).unwrap_or_default(),
        Err(_) => Map::new(), // 아직 파일이 없으면 빈 목록
    }
}

// 임시 파일에 쓴 뒤 바꿔치기 (쓰다 꺼져도 기존 파일이 깨지지 않게)
fn save(dir: &Path, map: &Map) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("todo-files.json.tmp");
    let body = serde_json::to_vec(map).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file(dir)).map_err(|e| e.to_string())
}

// 요청한 id만 (연결이 없는 id는 빼고)
fn pick(map: &Map, ids: &[String]) -> Map {
    ids.iter().filter_map(|i| map.get(i).filter(|v| !v.is_empty()).map(|v| (i.clone(), v.clone()))).collect()
}

// 이미 있으면 그대로, 없으면 맨 뒤에 (넣은 순서 유지)
fn add(map: &mut Map, id: &str, path: &str) {
    let v = map.entry(id.to_string()).or_default();
    if !v.iter().any(|p| p == path) { v.push(path.to_string()); }
}

fn remove(map: &mut Map, id: &str, path: &str) {
    if let Some(v) = map.get_mut(id) {
        v.retain(|p| p != path);
        if v.is_empty() { map.remove(id); }
    }
}

#[derive(serde::Serialize)]
pub struct Linked { path: String, exists: bool }

fn with_exists(m: Map) -> HashMap<String, Vec<Linked>> {
    m.into_iter().map(|(k, v)| (k, v.into_iter().map(|path| { let exists = Path::new(&path).exists(); Linked { path, exists } }).collect())).collect()
}

#[tauri::command]
pub fn todo_files(ids: Vec<String>, app: AppHandle) -> HashMap<String, Vec<Linked>> {
    with_exists(pick(&load(&crate::data_dir(&app)), &ids))
}

#[tauri::command]
pub fn todo_file_add(id: String, path: String, app: AppHandle) -> Result<(), String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    add(&mut m, &id, &path);
    save(&dir, &m).inspect_err(|e| crate::log::write(&format!("실패 할 일 파일 연결 저장: {e}")))
}

#[tauri::command]
pub fn todo_file_remove(id: String, path: String, app: AppHandle) -> Result<(), String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    remove(&mut m, &id, &path);
    save(&dir, &m).inspect_err(|e| crate::log::write(&format!("실패 할 일 파일 연결 저장: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("baro-todo-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn add_dedupes_and_keeps_order() {
        let mut m = Map::new();
        add(&mut m, "a", "/x/1.pdf"); add(&mut m, "a", "/x/2.pdf"); add(&mut m, "a", "/x/1.pdf");
        assert_eq!(m["a"], ["/x/1.pdf", "/x/2.pdf"]);
    }

    #[test]
    fn remove_drops_empty_key_and_ignores_missing() {
        let mut m = Map::new();
        add(&mut m, "a", "/x/1.pdf"); add(&mut m, "a", "/x/2.pdf");
        remove(&mut m, "a", "/x/1.pdf");
        assert_eq!(m["a"], ["/x/2.pdf"]);
        remove(&mut m, "a", "/nope"); remove(&mut m, "zzz", "/x/2.pdf");
        remove(&mut m, "a", "/x/2.pdf");
        assert!(!m.contains_key("a"));
    }

    #[test]
    fn pick_returns_only_requested_ids() {
        let mut m = Map::new();
        add(&mut m, "a", "/1"); add(&mut m, "b", "/2");
        let p = pick(&m, &["a".into(), "missing".into()]);
        assert_eq!(p.len(), 1);
        assert_eq!(p["a"], ["/1"]);
    }

    #[test]
    fn save_and_load_roundtrip_atomically() {
        let d = tmp("rt");
        assert!(load(&d).is_empty()); // 폴더·파일이 없어도 빈 목록
        let mut m = Map::new();
        add(&mut m, "a", "/1"); add(&mut m, "a", "/2");
        save(&d, &m).unwrap();
        assert!(!d.join("todo-files.json.tmp").exists());
        assert_eq!(load(&d)["a"], ["/1", "/2"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn exists_flag_reflects_disk() {
        let d = tmp("ex");
        std::fs::create_dir_all(&d).unwrap();
        let real = d.join("a.txt");
        std::fs::write(&real, "x").unwrap();
        let mut m = Map::new();
        add(&mut m, "t", real.to_str().unwrap()); add(&mut m, "t", "/definitely/not/here");
        let r = with_exists(m);
        assert!(r["t"][0].exists && !r["t"][1].exists);
        let _ = std::fs::remove_dir_all(&d);
    }
}
