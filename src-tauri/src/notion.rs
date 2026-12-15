// 노션 캘린더 합치기: 계정(통합 토큰)마다 공유된 DB 중 날짜 속성이 있는 DB의 일정을 읽어 하나로 합침
// 노션 캘린더 앱은 공개 API가 없어서, 노션 API로 같은 DB를 읽고 쓰면 노션 캘린더에도 그대로 보임
use crate::config::NotionAccount;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{sync::Mutex, time::{Duration, Instant}};

const API: &str = "https://api.notion.com/v1";
const VERSION: &str = "2022-06-28";

// 일정 DB: 제목·날짜 속성 이름, 완료 체크박스(없으면 None)
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Db { pub id: String, pub name: String, pub account: String, pub title_prop: String, pub date_prop: String, pub done_prop: Option<String> }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Event {
    pub id: String, pub title: String,
    pub start: String, pub end: Option<String>, // "2026-11-28" 또는 "2026-11-28T15:00:00.000+09:00"
    pub done: Option<bool>, pub url: String,
    pub account: String, pub color: String, pub db: String, pub db_id: String,
}

static DBS: Mutex<Option<(Instant, String, Vec<Db>)>> = Mutex::new(None);
static EVENTS: Mutex<Option<(Instant, String, Vec<Event>)>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
pub fn invalidate() { *lock(&EVENTS) = None; }
// ⌘R 새로고침: 새로 연결한 DB도 보이게 DB 목록까지 다시 읽기
pub fn invalidate_all() { invalidate(); *lock(&DBS) = None; }

// 방금 바꾼 일정 기억 (2분). 노션 조회는 바꾼 직후 잠깐 예전 값(지운 일정, 바뀌기 전 날짜·완료)을 돌려줄 수 있어서
// 그동안은 이 기록으로 덮어씀. 같은 기록을 파일(cal-changes.jsonl)에도 남겨서,
// 다른 프로세스(MCP 서버)에서 지우거나 바꾼 것도 앱이 2초 안에 알고 화면을 새로 그림
// kind: "upsert"(추가·수정: event 전체) | "done"(완료 체크) | "removed"(휴지통) | "restored"(되살림: 지움 기록만 취소)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Change {
    pub id: String, pub at: u64, pub kind: String,
    #[serde(default)] pub done: Option<bool>,
    #[serde(default)] pub event: Option<Event>,
}
const KEEP_SECS: u64 = 120;
static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());
static CHANGE_LOG: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

fn now_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn norm(id: &str) -> String { id.replace('-', "") }

// 앱과 MCP 서버가 같은 파일을 쓰도록 시작할 때 한 번
pub fn set_change_log(path: std::path::PathBuf) { let _ = CHANGE_LOG.set(path); }

fn read_log() -> Vec<Change> {
    let Some(p) = CHANGE_LOG.get() else { return vec![] };
    let t = now_secs();
    std::fs::read_to_string(p).unwrap_or_default().lines()
        .filter_map(|l| serde_json::from_str::<Change>(l).ok()).filter(|c| t.saturating_sub(c.at) < KEEP_SECS).collect()
}

fn record(c: Change) {
    invalidate();
    let t = now_secs();
    {
        let mut m = lock(&CHANGES);
        m.retain(|x| t.saturating_sub(x.at) < KEEP_SECS);
        m.push(c.clone());
    }
    let Some(p) = CHANGE_LOG.get() else { return };
    let mut all = read_log();
    all.push(c);
    let body: String = all.iter().filter_map(|x| serde_json::to_string(x).ok()).map(|l| l + "\n").collect();
    crate::log::warn("일정 변경 기록 쓰기", std::fs::write(p, body));
}

// 파일에 다른 프로세스가 남긴 새 기록이 있으면 가져옴 (있으면 true → 화면 새로 그리기)
pub fn sync_change_log() -> bool {
    let fresh: Vec<Change> = {
        let m = lock(&CHANGES);
        read_log().into_iter().filter(|c| !m.contains(c)).collect()
    };
    if fresh.is_empty() { return false; }
    lock(&CHANGES).extend(fresh);
    invalidate();
    true
}

// start~end 결과에 방금 바꾼 것을 덮어씀 (같은 일정은 가장 최근 기록만)
fn apply_changes(out: &mut Vec<Event>, start: &str, end: &str) {
    let t = now_secs();
    let mut list: Vec<Change> = lock(&CHANGES).iter().filter(|c| t.saturating_sub(c.at) < KEEP_SECS).cloned().collect();
    list.sort_by_key(|c| c.at);
    let mut last: Vec<Change> = vec![];
    for c in list { last.retain(|x| norm(&x.id) != norm(&c.id)); last.push(c); }
    for c in last {
        let id = norm(&c.id);
        match c.kind.as_str() {
            "removed" => out.retain(|e| norm(&e.id) != id),
            "done" => for e in out.iter_mut().filter(|e| norm(&e.id) == id && e.done.is_some()) { e.done = c.done; },
            "upsert" => if let Some(ev) = c.event {
                out.retain(|e| norm(&e.id) != id);
                if reaches(&ev, start) && ev.start.get(..10).unwrap_or(&ev.start) <= end.get(..10).unwrap_or(end) { out.push(ev); }
            },
            _ => {}
        }
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.title.cmp(&b.title)));
}

async fn call(token: &str, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value, String> {
    let mut req = reqwest::Client::new().request(method, format!("{API}{path}"))
        .bearer_auth(token).header("Notion-Version", VERSION).timeout(Duration::from_secs(15));
    if let Some(b) = body { req = req.json(&b); }
    let res = req.send().await.map_err(|e| format!("노션 연결 실패: {e}"))?;
    let status = res.status();
    let v: Value = res.json().await.map_err(|e| format!("노션 응답 오류: {e}"))?;
    if !status.is_success() {
        let msg = v["message"].as_str().unwrap_or("");
        return Err(match status.as_u16() {
            401 => "노션 토큰이 맞지 않아요. config.json의 토큰을 확인해 주세요.".into(),
            404 => "노션에서 찾을 수 없어요. DB에 통합을 연결했는지 확인해 주세요.".into(),
            _ => format!("노션 오류 {status}: {msg}"),
        });
    }
    Ok(v)
}

fn plain(rich: &Value) -> String {
    rich.as_array().map(|a| a.iter().filter_map(|t| t["plain_text"].as_str()).collect()).unwrap_or_default()
}

// 이름이 이 목록에 있으면 먼저 고름 (예: 날짜 속성이 여러 개일 때 "날짜")
fn pick_prop(props: &serde_json::Map<String, Value>, kind: &str, prefer: &[&str]) -> Option<String> {
    let mut names: Vec<&String> = props.iter().filter(|(_, p)| p["type"] == kind).map(|(n, _)| n).collect();
    names.sort();
    names.iter().find(|n| prefer.iter().any(|p| n.eq_ignore_ascii_case(p))).or(names.first()).map(|n| n.to_string())
}

// 검색 결과의 DB 하나 → 날짜 속성이 있으면 일정 DB
pub fn parse_db(v: &Value, account: &str) -> Option<Db> {
    let props = v["properties"].as_object()?;
    Some(Db {
        id: v["id"].as_str()?.to_string(),
        name: { let t = plain(&v["title"]); if t.is_empty() { "제목 없는 DB".into() } else { t } },
        account: account.to_string(),
        title_prop: pick_prop(props, "title", &[])?,
        date_prop: pick_prop(props, "date", &["날짜", "date", "일정", "마감", "due"])?,
        done_prop: pick_prop(props, "checkbox", &["완료", "done", "체크"]),
    })
}

pub fn parse_page(p: &Value, db: &Db, color: &str) -> Option<Event> {
    let props = &p["properties"];
    let date = &props[&db.date_prop]["date"];
    Some(Event {
        id: p["id"].as_str()?.to_string(),
        title: { let t = plain(&props[&db.title_prop]["title"]); if t.is_empty() { "(제목 없음)".into() } else { t } },
        start: date["start"].as_str()?.to_string(),
        end: date["end"].as_str().map(str::to_string),
        done: db.done_prop.as_ref().and_then(|d| props[d]["checkbox"].as_bool()),
        url: p["url"].as_str().unwrap_or_default().to_string(),
        account: db.account.clone(), color: color.to_string(), db: db.name.clone(), db_id: db.id.clone(),
    })
}

fn accounts_key(accts: &[NotionAccount]) -> String { accts.iter().map(|a| format!("{}:{}", a.name, a.token.len())).collect::<Vec<_>>().join(",") }

// 계정마다 공유된 일정 DB (10분 캐시). 실패한 계정은 오류 목록으로
pub async fn databases(accts: &[NotionAccount]) -> (Vec<Db>, Vec<String>) {
    let key = accounts_key(accts);
    if let Some((t, k, d)) = lock(&DBS).as_ref() { if *k == key && t.elapsed() < Duration::from_secs(600) { return (d.clone(), vec![]); } }
    let mut all = vec![];
    let mut errs = vec![];
    for a in accts.iter().filter(|a| !a.token.trim().is_empty()) {
        let body = json!({ "filter": { "property": "object", "value": "database" }, "page_size": 100 });
        match call(a.token.trim(), reqwest::Method::POST, "/search", Some(body)).await {
            Ok(v) => all.extend(v["results"].as_array().into_iter().flatten().filter_map(|d| parse_db(d, &a.name))
                .filter(|d| a.databases.is_empty() || a.databases.iter().any(|x| x.replace('-', "") == d.id.replace('-', "")))),
            Err(e) => errs.push(format!("{}: {e}", a.name)),
        }
    }
    if errs.is_empty() { *lock(&DBS) = Some((Instant::now(), key, all.clone())); }
    (all, errs)
}

// start~end(YYYY-MM-DD) 사이 일정. 두 계정 결과를 합쳐 시작 순으로 (20초 캐시: 여러 패널이 한꺼번에 부를 때만 묶음)
const CACHE_SECS: u64 = 20;
pub async fn events(accts: &[NotionAccount], start: &str, end: &str) -> Result<(Vec<Event>, Vec<String>), String> {
    let key = format!("{}|{start}|{end}", accounts_key(accts));
    let cached = lock(&EVENTS).as_ref().filter(|(t, k, _)| *k == key && t.elapsed() < Duration::from_secs(CACHE_SECS)).map(|(_, _, e)| e.clone());
    if let Some(mut e) = cached { apply_changes(&mut e, start, end); return Ok((e, vec![])); }
    let (dbs, mut errs) = databases(accts).await;
    let mut out = vec![];
    // 노션 날짜 필터는 시작일만 비교함 → 지난달에 시작해 이번 달까지 이어지는 일정이 빠지지 않게
    // 앞쪽을 넉넉히 넓혀 읽고, 끝나는 날(없으면 시작일)이 범위 안에 닿는 것만 남김
    let from = days_before(start, LOOKBACK_DAYS);
    for db in &dbs {
        let Some(a) = accts.iter().find(|a| a.name == db.account) else { continue };
        let filter = json!({ "and": [
            { "property": db.date_prop, "date": { "on_or_after": from } },
            { "property": db.date_prop, "date": { "on_or_before": end } } ] });
        let mut cursor: Option<String> = None;
        for _ in 0..5 { // 최대 500개
            let mut body = json!({ "filter": filter, "page_size": 100 });
            if let Some(c) = &cursor { body["start_cursor"] = json!(c); }
            match call(a.token.trim(), reqwest::Method::POST, &format!("/databases/{}/query", db.id), Some(body)).await {
                Ok(v) => {
                    out.extend(v["results"].as_array().into_iter().flatten().filter_map(|p| parse_page(p, db, &a.color)));
                    cursor = v["next_cursor"].as_str().map(str::to_string);
                    if !v["has_more"].as_bool().unwrap_or(false) || cursor.is_none() { break; }
                }
                Err(e) => { errs.push(format!("{} · {}: {e}", a.name, db.name)); break; }
            }
        }
    }
    out.retain(|e| reaches(e, start));
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.title.cmp(&b.title)));
    if errs.is_empty() { *lock(&EVENTS) = Some((Instant::now(), key, out.clone())); }
    apply_changes(&mut out, start, end);
    if out.is_empty() && !errs.is_empty() { return Err(errs.join("\n")); }
    Ok((out, errs))
}

// 여러 날 일정이 이만큼 앞에서 시작했어도 보이게 (학기 단위 일정까지)
const LOOKBACK_DAYS: i64 = 120;

// 일정이 start 날짜 이후까지 이어지나 (끝나는 날이 없으면 시작일 기준)
fn reaches(e: &Event, start: &str) -> bool {
    let last = e.end.as_deref().unwrap_or(&e.start);
    last.get(..10).unwrap_or(last) >= start.get(..10).unwrap_or(start)
}

// "YYYY-MM-DD"에서 n일 전 (형식이 다르면 그대로)
fn days_before(d: &str, n: i64) -> String {
    let p: Vec<i64> = d.get(..10).unwrap_or(d).split('-').filter_map(|s| s.parse().ok()).collect();
    let [y, m, day] = p[..] else { return d.to_string() };
    // 그레고리력 날짜 ↔ 일수 (Howard Hinnant의 days_from_civil)
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + day - 1;
    let z = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - n;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dd = doy - (153 * mp + 2) / 5 + 1;
    let mm = if mp < 10 { mp + 3 } else { mp - 9 };
    let yy = yoe + era * 400 + i64::from(mm <= 2);
    format!("{yy:04}-{mm:02}-{dd:02}")
}

#[cfg(test)]
mod range_tests {
    use super::*;

    // 방금 지운 일정은 노션이 아직 돌려줘도 빼고, 완료·수정·추가는 기록대로
    #[test]
    fn recent_changes_override_stale_results() {
        let mut e1 = ev("2026-12-13", None); e1.id = "aaaa-1".into(); e1.done = Some(false);
        let mut e2 = ev("2026-12-14", None); e2.id = "bbbb-2".into(); e2.done = Some(false);
        let mut e3 = ev("2026-12-15", None); e3.id = "cccc-3".into(); e3.title = "새 일정".into();
        let mut moved = e2.clone(); moved.start = "2027-03-01".into(); // 범위 밖으로 옮김
        let t = now_secs();
        lock(&CHANGES).extend([
            Change { id: "aaaa1".into(), at: t, kind: "done".into(), done: Some(true), event: None },
            Change { id: "cccc-3".into(), at: t, kind: "upsert".into(), done: None, event: Some(e3) },
            Change { id: "bbbb-2".into(), at: t, kind: "upsert".into(), done: None, event: Some(moved) },
            Change { id: "dddd-4".into(), at: t, kind: "removed".into(), done: None, event: None },
            Change { id: "eeee-5".into(), at: t - 1, kind: "removed".into(), done: None, event: None },
            Change { id: "eeee-5".into(), at: t, kind: "restored".into(), done: None, event: None },
            Change { id: "ffff-6".into(), at: t - KEEP_SECS - 1, kind: "removed".into(), done: None, event: None }, // 오래됨
        ]);
        let mut e4 = ev("2026-12-16", None); e4.id = "dddd-4".into();
        let mut e5 = ev("2026-12-16", None); e5.id = "eeee-5".into();
        let mut e6 = ev("2026-12-16", None); e6.id = "ffff-6".into();
        let mut out = vec![e1, e2, e4, e5, e6];
        apply_changes(&mut out, "2026-12-01", "2026-12-31");
        let ids: Vec<&str> = out.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["aaaa-1", "cccc-3", "eeee-5", "ffff-6"]);
        assert_eq!(out[0].done, Some(true));
    }
    fn ev(start: &str, end: Option<&str>) -> Event {
        Event { id: String::new(), title: String::new(), start: start.into(), end: end.map(Into::into), done: None, url: String::new(),
          account: String::new(), color: String::new(), db: String::new(), db_id: String::new() }
    }
    #[test]
    fn days_before_crosses_months_and_years() {
        assert_eq!(days_before("2026-11-29", 120), "2026-08-01");
        assert_eq!(days_before("2026-03-01", 1), "2026-02-28");
        assert_eq!(days_before("2024-03-01", 1), "2024-02-29");
        assert_eq!(days_before("2027-01-02", 5), "2026-12-28");
        assert_eq!(days_before("junk", 3), "junk");
    }
    #[test]
    fn keeps_events_that_run_into_the_range() {
        assert!(reaches(&ev("2026-11-28", Some("2026-12-17")), "2026-11-29")); // 지난달 시작, 이번 달까지
        assert!(reaches(&ev("2026-12-03T15:00:00.000+09:00", None), "2026-11-29"));
        assert!(!reaches(&ev("2026-11-20", Some("2026-11-25")), "2026-11-29")); // 범위 전에 끝남
        assert!(!reaches(&ev("2026-11-20", None), "2026-11-29"));
    }
}

fn token<'a>(accts: &'a [NotionAccount], account: &str) -> Result<&'a str, String> {
    accts.iter().find(|a| a.name == account).map(|a| a.token.trim()).filter(|t| !t.is_empty())
        .ok_or_else(|| format!("노션 계정 '{account}'의 토큰이 없어요"))
}

// 할 일 만들기: 고른 DB에 제목·날짜(필요하면 완료=false)로 페이지 생성
pub async fn create(accts: &[NotionAccount], db: &Db, title: &str, start: &str, end: Option<&str>) -> Result<(), String> {
    create_page(accts, db, title, start, end).await.map(|_| ())
}

// create + 새 페이지 id 돌려주기 (복사에서 본문을 붙일 때 씀)
pub async fn create_page(accts: &[NotionAccount], db: &Db, title: &str, start: &str, end: Option<&str>) -> Result<String, String> {
    let mut props = json!({
        db.title_prop.clone(): { "title": [{ "text": { "content": title } }] },
        db.date_prop.clone(): { "date": { "start": start, "end": end } },
    });
    if let Some(d) = &db.done_prop { props[d] = json!({ "checkbox": false }); }
    let v = call(token(accts, &db.account)?, reqwest::Method::POST, "/pages", Some(json!({ "parent": { "database_id": db.id }, "properties": props }))).await?;
    let color = accts.iter().find(|a| a.name == db.account).map(|a| a.color.clone()).unwrap_or_default();
    record_upsert(&v, db, &color);
    Ok(v["id"].as_str().unwrap_or_default().to_string())
}

// 다른 날로 복사: 같은 DB에 같은 제목·새 날짜(완료는 미완료)로 새 페이지. with_body면 글로 되돌릴 수 있는 본문도 복사
// 돌려주는 값: 본문을 못 옮겼으면 이유 (일정 자체는 만들어짐)
pub async fn copy_to(accts: &[NotionAccount], account: &str, page: &str, db: &Db, title: &str, start: &str, end: Option<&str>, with_body: bool) -> Result<Option<String>, String> {
    let tk = token(accts, account)?;
    let body = if with_body { Some(blocks_to_text(&page_blocks(tk, page).await?)) } else { None };
    let new_id = create_page(accts, db, title, start, end).await?;
    let Some((text, editable)) = body else { return Ok(None) };
    if text.is_empty() { return Ok(None); }
    if !editable { return Ok(Some("본문에 노션에서만 다룰 수 있는 내용이 있어 본문은 복사하지 않았어요".into())); }
    for chunk in text_to_blocks(&text).chunks(100) {
        if let Err(e) = call(tk, reqwest::Method::PATCH, &format!("/blocks/{new_id}/children"), Some(json!({ "children": chunk }))).await {
            return Ok(Some(format!("일정은 복사했지만 본문을 옮기지 못했어요: {e}")));
        }
    }
    Ok(None)
}

pub async fn set_done(accts: &[NotionAccount], account: &str, page: &str, prop: &str, done: bool) -> Result<(), String> {
    call(token(accts, account)?, reqwest::Method::PATCH, &format!("/pages/{page}"), Some(json!({ "properties": { prop: { "checkbox": done } } }))).await?;
    record(Change { id: page.into(), at: now_secs(), kind: "done".into(), done: Some(done), event: None });
    Ok(())
}

// 수정: 제목·날짜를 한 번에 (end가 있으면 기간)
pub async fn edit(accts: &[NotionAccount], account: &str, page: &str, db: &Db, title: &str, start: &str, end: Option<&str>) -> Result<(), String> {
    let props = json!({
        db.title_prop.clone(): { "title": [{ "text": { "content": title } }] },
        db.date_prop.clone(): { "date": { "start": start, "end": end } },
    });
    let v = call(token(accts, account)?, reqwest::Method::PATCH, &format!("/pages/{page}"), Some(json!({ "properties": props }))).await?;
    let color = accts.iter().find(|a| a.name == account).map(|a| a.color.clone()).unwrap_or_default();
    record_upsert(&v, db, &color);
    Ok(())
}

// 삭제 = 노션 휴지통으로 (restore=true면 되살리기)
pub async fn trash(accts: &[NotionAccount], account: &str, page: &str, restore: bool) -> Result<(), String> {
    call(token(accts, account)?, reqwest::Method::PATCH, &format!("/pages/{page}"), Some(json!({ "archived": !restore }))).await?;
    record(Change { id: page.into(), at: now_secs(), kind: if restore { "restored" } else { "removed" }.into(), done: None, event: None });
    Ok(())
}

// 추가·수정 응답(페이지 전체)을 일정으로 바꿔 기억. 읽을 수 없으면 캐시만 비움
fn record_upsert(page: &Value, db: &Db, color: &str) {
    match parse_page(page, db, color) {
        Some(ev) => record(Change { id: ev.id.clone(), at: now_secs(), kind: "upsert".into(), done: None, event: Some(ev) }),
        None => invalidate(),
    }
}

// 화면에서 DB id로 DB 정보 찾기
pub async fn find_db(accts: &[NotionAccount], id: &str) -> Result<Db, String> {
    let (dbs, _) = databases(accts).await;
    dbs.into_iter().find(|d| d.id == id).ok_or_else(|| "그 DB를 찾을 수 없어요".into())
}

// ── 할 일 세부사항 = 노션 페이지 본문 ────────────────────────────────
// 글로 되돌릴 수 있는 블록(문단·목록·할 일·제목·인용·구분선)만 다룸. 그 밖의 것이 하나라도 있으면 읽기 전용
#[derive(Serialize)]
pub struct PageText { pub text: String, pub editable: bool }

// 글 한 줄 → (블록 종류, 내용). 위 변환의 반대
fn parse_line(line: &str) -> (&'static str, &str, Option<bool>) {
    if line == "---" { return ("divider", "", None); }
    if let Some(r) = line.strip_prefix("- [ ] ") { return ("to_do", r, Some(false)); }
    if let Some(r) = line.strip_prefix("- [x] ") { return ("to_do", r, Some(true)); }
    if let Some(r) = line.strip_prefix("- ") { return ("bulleted_list_item", r, None); }
    if let Some(r) = line.strip_prefix("### ") { return ("heading_3", r, None); }
    if let Some(r) = line.strip_prefix("## ") { return ("heading_2", r, None); }
    if let Some(r) = line.strip_prefix("# ") { return ("heading_1", r, None); }
    if let Some(r) = line.strip_prefix("> ") { return ("quote", r, None); }
    let d = line.chars().take_while(char::is_ascii_digit).count();
    if d > 0 { if let Some(r) = line[d..].strip_prefix(". ") { return ("numbered_list_item", r, None); } }
    ("paragraph", line, None)
}

// 노션 rich_text는 한 덩어리 2000자까지라 길면 나눔
fn rich(text: &str) -> Vec<Value> {
    let chars: Vec<char> = text.chars().collect();
    chars.chunks(2000).map(|c| json!({ "type": "text", "text": { "content": c.iter().collect::<String>() } })).collect()
}

pub fn text_to_blocks(text: &str) -> Vec<Value> {
    let text = text.replace('\r', "");
    let text = text.trim_end_matches('\n');
    if text.is_empty() { return vec![]; }
    text.split('\n').map(|line| {
        let (kind, body, checked) = parse_line(line);
        if kind == "divider" { return json!({ "object": "block", "type": "divider", "divider": {} }); }
        let mut inner = json!({ "rich_text": rich(body) });
        if let Some(c) = checked { inner["checked"] = json!(c); }
        json!({ "object": "block", "type": kind, kind: inner })
    }).collect()
}

// 서식(굵게·링크·멘션 등)이나 줄바꿈이 있으면 글로 바꿀 때 잃으므로 false
fn rich_plain_ok(rt: &Value) -> bool {
    let Some(a) = rt.as_array() else { return false };
    a.iter().all(|t| {
        t["type"] == "text" && t["text"]["link"].is_null()
            && !t["plain_text"].as_str().unwrap_or("").contains('\n')
            && ["bold", "italic", "strikethrough", "underline", "code"].iter().all(|k| t["annotations"][k] != true)
            && t["annotations"]["color"].as_str().is_none_or(|c| c == "default")
    })
}

// 블록들 → (글, 안전하게 고칠 수 있는지)
pub fn blocks_to_text(blocks: &[Value]) -> (String, bool) {
    let mut ok = true;
    let mut lines = vec![];
    for b in blocks {
        let kind = b["type"].as_str().unwrap_or("");
        if b["has_children"] == true { ok = false; }
        let line = match kind {
            "divider" => "---".to_string(),
            "paragraph" | "bulleted_list_item" | "numbered_list_item" | "to_do" | "heading_1" | "heading_2" | "heading_3" | "quote" => {
                let inner = &b[kind];
                if !rich_plain_ok(&inner["rich_text"]) || inner["is_toggleable"] == true || inner["color"].as_str().is_some_and(|c| c != "default") { ok = false; }
                let t = plain(&inner["rich_text"]);
                let line = match kind {
                    "bulleted_list_item" => format!("- {t}"),
                    "numbered_list_item" => format!("1. {t}"),
                    "to_do" => format!("- [{}] {t}", if inner["checked"] == true { "x" } else { " " }),
                    "heading_1" => format!("# {t}"),
                    "heading_2" => format!("## {t}"),
                    "heading_3" => format!("### {t}"),
                    "quote" => format!("> {t}"),
                    _ => t,
                };
                // 문단 글이 "- " 같은 모양이면 다시 쓸 때 다른 블록이 되므로 막음
                if kind == "paragraph" && parse_line(&line).0 != "paragraph" { ok = false; }
                line
            }
            _ => { ok = false; String::new() }
        };
        if kind != "divider" && !["paragraph", "bulleted_list_item", "numbered_list_item", "to_do", "heading_1", "heading_2", "heading_3", "quote"].contains(&kind) { continue; }
        lines.push(line);
    }
    (lines.join("\n"), ok)
}

async fn page_blocks(tk: &str, page: &str) -> Result<Vec<Value>, String> {
    let (mut all, mut cursor) = (vec![], None::<String>);
    loop {
        let mut path = format!("/blocks/{page}/children?page_size=100");
        if let Some(c) = &cursor { path.push_str(&format!("&start_cursor={c}")); }
        let v = call(tk, reqwest::Method::GET, &path, None).await?;
        all.extend(v["results"].as_array().cloned().unwrap_or_default());
        match (v["has_more"] == true, v["next_cursor"].as_str()) { (true, Some(c)) => cursor = Some(c.to_string()), _ => break }
    }
    Ok(all)
}

pub async fn page_text(accts: &[NotionAccount], account: &str, page: &str) -> Result<PageText, String> {
    let (text, editable) = blocks_to_text(&page_blocks(token(accts, account)?, page).await?);
    Ok(PageText { text, editable })
}

// 새 블록을 먼저 붙이고 그다음 예전 블록을 지움: 붙이기가 실패해도 아무것도 안 지워짐
pub async fn set_page_text(accts: &[NotionAccount], account: &str, page: &str, text: &str) -> Result<(), String> {
    let tk = token(accts, account)?;
    let old = page_blocks(tk, page).await?;
    if !blocks_to_text(&old).1 { return Err("노션에서만 고칠 수 있는 내용이 있어서 여기서는 저장하지 않았어요".into()); }
    for chunk in text_to_blocks(text).chunks(100) {
        call(tk, reqwest::Method::PATCH, &format!("/blocks/{page}/children"), Some(json!({ "children": chunk }))).await
            .map_err(|e| format!("세부사항을 저장하지 못했어요 (기존 내용은 그대로예요): {e}"))?;
    }
    for b in &old {
        if let Some(id) = b["id"].as_str() {
            call(tk, reqwest::Method::DELETE, &format!("/blocks/{id}"), None).await
                .map_err(|e| format!("새 내용은 저장했지만 예전 내용을 지우다 멈췄어요. 노션에서 중복된 부분을 지워 주세요: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_json() -> Value {
        json!({ "id": "db1", "title": [{ "plain_text": "할 일" }], "properties": {
            "이름": { "type": "title" }, "생성일": { "type": "date" }, "날짜": { "type": "date" }, "완료": { "type": "checkbox" } } })
    }

    #[test]
    fn db_picks_preferred_date_and_checkbox() {
        let d = parse_db(&db_json(), "개인").unwrap();
        assert_eq!((d.name.as_str(), d.title_prop.as_str(), d.date_prop.as_str(), d.done_prop.as_deref()), ("할 일", "이름", "날짜", Some("완료")));
        assert_eq!(d.account, "개인");
    }

    #[test]
    fn db_without_date_is_skipped() {
        let v = json!({ "id": "x", "title": [], "properties": { "이름": { "type": "title" } } });
        assert!(parse_db(&v, "a").is_none());
    }

    #[test]
    fn page_becomes_event() {
        let d = parse_db(&db_json(), "회사").unwrap();
        let p = json!({ "id": "p1", "url": "https://www.notion.so/p1", "properties": {
            "이름": { "title": [{ "plain_text": "회의" }] },
            "날짜": { "date": { "start": "2026-11-28T15:00:00.000+09:00", "end": null } },
            "완료": { "checkbox": true } } });
        let e = parse_page(&p, &d, "#f59e0b").unwrap();
        assert_eq!((e.title.as_str(), e.start.as_str(), e.done, e.account.as_str(), e.color.as_str()), ("회의", "2026-11-28T15:00:00.000+09:00", Some(true), "회사", "#f59e0b"));
        let empty = json!({ "id": "p2", "properties": { "이름": { "title": [] }, "날짜": { "date": null } } });
        assert!(parse_page(&empty, &d, "").is_none());
    }

    fn blk(kind: &str, text: &str) -> Value {
        json!({ "type": kind, kind: { "rich_text": [{ "type": "text", "text": { "content": text, "link": null }, "plain_text": text,
            "annotations": { "bold": false, "italic": false, "strikethrough": false, "underline": false, "code": false, "color": "default" } }] } })
    }

    #[test]
    fn text_blocks_round_trip() {
        let src = "# 제목\n문단\n\n- 가\n1. 나\n- [ ] 할\n- [x] 함\n> 인용\n---\n### 작은 제목";
        let blocks = text_to_blocks(src);
        assert_eq!(blocks.len(), 10);
        assert_eq!(blocks[0]["type"], "heading_1");
        assert_eq!(blocks[6]["to_do"]["checked"], true);
        // 노션이 돌려주는 모양(plain_text 포함)으로 만들어 다시 글로
        let back: Vec<Value> = blocks.iter().map(|b| {
            let k = b["type"].as_str().unwrap();
            let mut b = b.clone();
            if let Some(a) = b[k]["rich_text"].as_array_mut() { for t in a { t["plain_text"] = t["text"]["content"].clone(); t["annotations"] = json!({ "bold": false, "color": "default" }); } }
            b
        }).collect();
        assert_eq!(blocks_to_text(&back), (src.to_string(), true));
    }

    #[test]
    fn long_line_split_and_empty() {
        let b = text_to_blocks(&"가".repeat(4500));
        assert_eq!(b[0]["paragraph"]["rich_text"].as_array().unwrap().len(), 3);
        assert!(text_to_blocks("").is_empty() && text_to_blocks("\n\n").is_empty());
    }

    #[test]
    fn unsupported_or_lossy_is_read_only() {
        let (t, ok) = blocks_to_text(&[blk("paragraph", "읽기"), json!({ "type": "image", "image": {} })]);
        assert_eq!((t.as_str(), ok), ("읽기", false));
        let mut kids = blk("paragraph", "a"); kids["has_children"] = json!(true);
        assert!(!blocks_to_text(&[kids]).1);
        let mut bold = blk("paragraph", "a"); bold["paragraph"]["rich_text"][0]["annotations"]["bold"] = json!(true);
        assert!(!blocks_to_text(&[bold]).1);
        assert!(!blocks_to_text(&[blk("paragraph", "- 목록처럼 보이는 문단")]).1);
        assert!(!blocks_to_text(&[blk("paragraph", "두\n줄")]).1);
        assert!(!blocks_to_text(&[blk("code", "x")]).1);
        assert_eq!(blocks_to_text(&[]), (String::new(), true));
    }
}
