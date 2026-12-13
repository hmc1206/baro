// 알바 가계부: 시급을 붙인 일정 { "<일정 id>": { title, start, end, wage } }을 data_dir/ledger.json에 저장
// 노션·TimeTree에는 아무것도 보내지 않음 (이 Mac에만). 시간·제목은 일정을 읽을 때마다 최신으로 맞춤(ledger_sync)
// 월 합계(번 돈·일한 시간)는 화면(ledger.ts)에서 계산
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub start: String,          // "2026-12-11T09:00:00.000+09:00"
    pub end: Option<String>,    // 끝 시각이 없으면 일한 시간을 알 수 없음
    pub wage: Option<u32>,      // 시급(원). 비면 나중에 입력
}

type Map = HashMap<String, Entry>;

fn file(dir: &Path) -> PathBuf { dir.join("ledger.json") }

fn load(dir: &Path) -> Map {
    match std::fs::read(file(dir)) {
        Ok(b) => crate::log::warn("알바 가계부 읽기", serde_json::from_slice(&b)).unwrap_or_default(),
        Err(_) => Map::new(),
    }
}

// 임시 파일에 쓴 뒤 바꿔치기 (쓰다 꺼져도 기존 파일이 깨지지 않게)
fn save(dir: &Path, map: &Map) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("ledger.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(map).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file(dir)).map_err(|e| e.to_string())
}

// 읽어 온 일정으로 가계부에 있는 항목의 제목·시간을 맞춤. 바뀐 게 있으면 true
fn sync(map: &mut Map, items: &[(String, String, String, Option<String>)]) -> bool {
    let mut changed = false;
    for (id, title, start, end) in items {
        if let Some(e) = map.get_mut(id) {
            if &e.title != title || &e.start != start || &e.end != end {
                e.title = title.clone(); e.start = start.clone(); e.end = end.clone();
                changed = true;
            }
        }
    }
    changed
}

// 헤이 맥(MCP)용: 항목 하나 넣기 (이미 있으면 false), 같은 제목의 가장 최근 시급
pub fn insert(dir: &Path, id: &str, e: Entry) -> Result<bool, String> {
    let mut m = load(dir);
    if m.contains_key(id) || m.values().any(|x| x.title == e.title && x.start == e.start) { return Ok(false); }
    m.insert(id.to_string(), e);
    save(dir, &m)?;
    Ok(true)
}
pub fn last_wage(dir: &Path, title: &str) -> Option<u32> {
    load(dir).values().filter(|e| e.title == title && e.wage.is_some()).max_by(|a, b| a.start.cmp(&b.start)).and_then(|e| e.wage)
}
pub fn last_title(dir: &Path) -> Option<String> {
    load(dir).values().max_by(|a, b| a.start.cmp(&b.start)).map(|e| e.title.clone())
}

#[tauri::command]
pub fn ledger_all(app: AppHandle) -> Map { load(&crate::data_dir(&app)) }

// 가계부에 넣기(entry 있음)·빼기(None)
#[tauri::command]
pub fn ledger_set(id: String, entry: Option<Entry>, app: AppHandle) -> Result<Map, String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    match entry { Some(e) => { m.insert(id, e); } None => { m.remove(&id); } }
    save(&dir, &m)?;
    Ok(m)
}

// 시급만 바꾸기 (나중에 입력)
#[tauri::command]
pub fn ledger_wage(id: String, wage: Option<u32>, app: AppHandle) -> Result<Map, String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    let e = m.get_mut(&id).ok_or("가계부에 없는 일정이에요")?;
    e.wage = wage;
    save(&dir, &m)?;
    Ok(m)
}

// 같은 제목 일정 여러 개를 한 번에 넣기 (이미 있는 건 그대로)
#[tauri::command]
pub fn ledger_add_many(items: Vec<(String, Entry)>, app: AppHandle) -> Result<Map, String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    for (id, e) in items { m.entry(id).or_insert(e); }
    save(&dir, &m)?;
    Ok(m)
}

// 같은 제목의 시급을 한 번에 (only_empty면 시급이 빈 것만)
fn wage_title(map: &mut Map, title: &str, wage: Option<u32>, only_empty: bool) -> usize {
    let mut n = 0;
    for e in map.values_mut().filter(|e| e.title == title && (!only_empty || e.wage.is_none())) { e.wage = wage; n += 1; }
    n
}
#[tauri::command]
pub fn ledger_wage_title(title: String, wage: Option<u32>, only_empty: bool, app: AppHandle) -> Result<Map, String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    if wage_title(&mut m, &title, wage, only_empty) > 0 { save(&dir, &m)?; }
    Ok(m)
}

// 일정을 새로 읽었을 때: (id, 제목, 시작, 끝) 목록으로 맞춤
#[tauri::command]
pub fn ledger_sync(items: Vec<(String, String, String, Option<String>)>, app: AppHandle) -> Result<Map, String> {
    let dir = crate::data_dir(&app);
    let mut m = load(&dir);
    if sync(&mut m, &items) { save(&dir, &m)?; }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(start: &str, wage: Option<u32>) -> Entry { Entry { title: "쿠팡".into(), start: start.into(), end: None, wage } }

    #[test]
    fn sync_updates_only_known_and_changed() {
        let mut m: Map = [("a".to_string(), e("2026-12-01T09:00:00+09:00", Some(10320)))].into();
        let same = vec![("a".to_string(), "쿠팡".to_string(), "2026-12-01T09:00:00+09:00".to_string(), None)];
        assert!(!sync(&mut m, &same));
        let moved = vec![
            ("a".to_string(), "쿠팡 야간".to_string(), "2026-12-02T21:00:00+09:00".to_string(), Some("2026-12-03T06:00:00+09:00".to_string())),
            ("b".to_string(), "모르는 일정".to_string(), "2026-12-02".to_string(), None),
        ];
        assert!(sync(&mut m, &moved));
        assert_eq!(m.len(), 1);
        assert_eq!(m["a"].title, "쿠팡 야간");
        assert_eq!(m["a"].wage, Some(10320)); // 시급은 그대로
    }

    #[test]
    fn wage_by_title() {
        let mut m: Map = [("a".to_string(), e("2026-12-01T09:00:00+09:00", None)), ("b".to_string(), e("2026-12-02T09:00:00+09:00", Some(9000))),
            ("c".to_string(), Entry { title: "과외".into(), ..e("2026-12-03", None) })].into();
        assert_eq!(wage_title(&mut m, "쿠팡", Some(11000), true), 1);
        assert_eq!((m["a"].wage, m["b"].wage, m["c"].wage), (Some(11000), Some(9000), None));
        assert_eq!(wage_title(&mut m, "쿠팡", Some(12000), false), 2);
        assert_eq!(m["b"].wage, Some(12000));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("baro-ledger-{}", std::process::id()));
        let m: Map = [("a".to_string(), e("2026-12-01T09:00:00+09:00", None))].into();
        save(&dir, &m).unwrap();
        assert_eq!(load(&dir), m);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// 그 달(YYYY-MM, 시작 날짜 기준) 합계: (번 돈, 일한 시간, 일정 수, 시급 없는 수, 시간 없는 수). 화면 ledger.ts의 monthSum과 같은 규칙 (MCP 헤이 맥용)
pub fn month_sum(dir: &Path, ym: &str) -> (u64, f64, usize, usize, usize) {
    let (mut pay, mut hours, mut count, mut no_wage, mut no_time) = (0u64, 0f64, 0usize, 0usize, 0usize);
    for e in load(dir).values() {
        if e.start.get(..7) != Some(ym) { continue; }
        count += 1;
        let h = match (&e.end, e.start.len() > 10) {
            (Some(end), true) if end.len() > 10 => match (chrono::DateTime::parse_from_rfc3339(&e.start), chrono::DateTime::parse_from_rfc3339(end)) {
                (Ok(a), Ok(b)) => Some((b - a).num_seconds() as f64 / 3600.0).filter(|h| *h > 0.0),
                _ => None,
            },
            _ => None,
        };
        let Some(h) = h else { no_time += 1; continue };
        hours += h;
        match e.wage { Some(w) => pay += (h * w as f64).round() as u64, None => no_wage += 1 }
    }
    (pay, hours, count, no_wage, no_time)
}
