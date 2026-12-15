// MCP 서버 (stdio): `baro --mcp`로 실행하면 창 없이 Claude Code·헤이 맥 같은 도구에 노트 검색·읽기, 노션 할 일 보기·추가,
// 빠른 메모·아침 브리핑·알바 가계부·뉴스·다음 공부(mcp_extra.rs)를 열어 줌
// 등록: claude mcp add baro -- /Applications/Baro.app/Contents/MacOS/baro --mcp
// 표준 출력은 JSON-RPC 응답 전용 (로그는 log::write로 파일에만). 캐시 파일은 읽기만 하고 저장하지 않음 (앱과 동시에 써서 깨지지 않게)
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

const PROTOCOL: &str = "2025-06-18";

fn data_dir() -> PathBuf {
    std::env::var("HOME").map(PathBuf::from).unwrap_or_default().join("Library/Application Support/dev.hmc.baro")
}
// 키체인에서 비밀을 읽는 데 수십 초 걸릴 때가 있어서 10분 동안 기억해 둠 (헤이 맥은 서버를 계속 띄워 두고 씀)
static CFG: std::sync::Mutex<Option<(std::time::Instant, crate::config::Config)>> = std::sync::Mutex::new(None);
fn load() -> Result<crate::config::Config, String> {
    let mut g = CFG.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, c)) = g.as_ref() { if t.elapsed().as_secs() < 600 { return Ok(c.clone()); } }
    let c = crate::config::load(&data_dir().join("config.json"))?;
    *g = Some((std::time::Instant::now(), c.clone()));
    Ok(c)
}
// 비밀이 필요 없는 도구(메모·다음 공부)는 키체인을 건드리지 않음
fn load_plain() -> Result<crate::config::Config, String> { crate::config::load_plain(&data_dir().join("config.json")) }

pub fn run() {
    crate::vault::init(&data_dir().join("note-cache.json"));
    crate::embed::init(&data_dir().join("embed-cache.bin"));
    crate::notion::set_change_log(data_dir().join("cal-changes.jsonl")); // 지우거나 바꾸면 앱 화면이 바로 따라오게
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio");
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() { continue; }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            reply(&mut out, json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "JSON을 읽을 수 없어요" } }));
            continue;
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // 알림(notifications/*)은 답하지 않음
        let res = match msg["method"].as_str().unwrap_or_default() {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "baro", "version": env!("CARGO_PKG_VERSION") },
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let (name, args) = (msg["params"]["name"].as_str().unwrap_or_default(), &msg["params"]["arguments"]);
                let r = rt.block_on(call(name, args));
                Ok(match r {
                    Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
                    Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                })
            }
            m => Err(json!({ "code": -32601, "message": format!("모르는 메서드: {m}") })),
        };
        reply(&mut out, match res {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
        });
    }
}

fn reply(out: &mut impl Write, v: Value) {
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn tools() -> Value {
    json!([
        { "name": "search_notes",
          "description": "Search the user's Obsidian vault (MyBrain) with Baro's hybrid search (BM25 + Korean bigrams, plus bge-m3 semantic search when Ollama is running). Returns the top notes with vault-relative paths and short excerpts. Password notes are excluded.",
          "inputSchema": { "type": "object", "properties": {
              "query": { "type": "string", "description": "Search words or a question (Korean or English)" },
              "limit": { "type": "integer", "description": "Number of notes (1-10, default 5)" } },
            "required": ["query"] } },
        { "name": "read_note",
          "description": "Read one note from the vault in full. `path` is vault-relative, as returned by search_notes (e.g. 01_Projects/Baro/Baro.md). Password notes cannot be read.",
          "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] } },
        { "name": "list_todos",
          "description": "List the user's Notion todos/events (all connected accounts merged) between two dates, inclusive. Each line: date/time, done state, title, account·database, id.",
          "inputSchema": { "type": "object", "properties": {
              "start": { "type": "string", "description": "YYYY-MM-DD (default today)" },
              "end": { "type": "string", "description": "YYYY-MM-DD (default start)" } } } },
        { "name": "add_todo",
          "description": "Add a todo to the user's first Notion calendar database (same as Baro's add box).",
          "inputSchema": { "type": "object", "properties": {
              "title": { "type": "string" },
              "date": { "type": "string", "description": "YYYY-MM-DD (default today)" },
              "time": { "type": "string", "description": "HH:MM 24h, optional" },
              "end_date": { "type": "string", "description": "YYYY-MM-DD for a multi-day todo, optional" },
              "end_time": { "type": "string", "description": "HH:MM 24h end time, optional (needs time; earlier than time = next day)" },
              "calendar": { "type": "string", "description": "Which Notion DB: part of its account or name (e.g. '과제', '회사'). Default: first DB" } },
            "required": ["title"] } },
        { "name": "delete_todo",
          "description": "Move a Notion todo/event to the Notion trash. `id` is the id= from list_todos. Confirm with the user first.",
          "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] } },
        { "name": "update_todo",
          "description": "Change a Notion todo/event's title, date and/or time (only the given fields). A multi-day/timed event keeps its length. `id` is the id= from list_todos. Confirm with the user first.",
          "inputSchema": { "type": "object", "properties": {
              "id": { "type": "string" },
              "title": { "type": "string" },
              "date": { "type": "string", "description": "YYYY-MM-DD" },
              "time": { "type": "string", "description": "HH:MM 24h" } },
            "required": ["id"] } },
        { "name": "complete_todo",
          "description": "Mark a Notion todo as done (or not done with done=false) using its checkbox. `id` is the id= from list_todos.",
          "inputSchema": { "type": "object", "properties": {
              "id": { "type": "string" },
              "done": { "type": "boolean", "description": "default true" } },
            "required": ["id"] } },
        { "name": "quick_memo",
          "description": "Append one line to today's Daily note in the vault (03_Daily/YYYY-MM-DD.md, '- HH:MM text'), same as Baro's quick memo.",
          "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] } },
        { "name": "morning_brief",
          "description": "Today's brief: unfinished todos for today (with times) and overdue todos from the last 14 days, from Notion.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "ledger_month",
          "description": "Part-time job ledger: pay (KRW) and hours for a month and the month before (only data on this Mac).",
          "inputSchema": { "type": "object", "properties": { "month": { "type": "string", "description": "YYYY-MM (default this month)" } } } },
        { "name": "ai_news",
          "description": "Latest Korean Google News headlines for a topic (e.g. 'AI 뉴스', 'OpenAI'). Empty query = top news.",
          "inputSchema": { "type": "object", "properties": { "query": { "type": "string" } } } },
        { "name": "memo_read",
          "description": "Today's memos from the Daily note (lines '- HH:MM text', not autosave log lines). Each line has i= for memo_remove.",
          "inputSchema": { "type": "object", "properties": { "date": { "type": "string", "description": "YYYY-MM-DD (default today)" } } } },
        { "name": "memo_remove",
          "description": "Remove one memo from the Daily note. `index` is i= and `first` the exact line from memo_read. Confirm with the user first.",
          "inputSchema": { "type": "object", "properties": {
              "index": { "type": "integer" }, "first": { "type": "string" },
              "date": { "type": "string", "description": "YYYY-MM-DD (default today)" } },
            "required": ["index", "first"] } },
        { "name": "ledger_log",
          "description": "Record a part-time shift in the ledger. If a todo with that title exists on the date it is added; otherwise a Notion event is created from start/end (HH:MM; end before start = overnight). Wage comes from the latest entry with the same title. Title defaults to the latest ledger title. Confirm with the user first.",
          "inputSchema": { "type": "object", "properties": {
              "title": { "type": "string" }, "date": { "type": "string", "description": "YYYY-MM-DD (default today)" },
              "start": { "type": "string", "description": "HH:MM" }, "end": { "type": "string", "description": "HH:MM" } } } },
        { "name": "study_check",
          "description": "Set a curriculum concept's state (완료 default, 학습 중, 복습 필요). Without name it uses that field's next-up concept (same rule as next_study). field: frontend/backend/cs/security/ai or 프론트엔드/백엔드/CS/보안/AI.",
          "inputSchema": { "type": "object", "properties": {
              "field": { "type": "string" }, "name": { "type": "string" },
              "state": { "type": "string", "description": "완료 | 학습 중 | 복습 필요 | 학습 전" } } } },
        { "name": "next_study",
          "description": "What to study next in each curriculum field (frontend, backend, CS, security, AI), using Baro's 'next up' rule and progress.",
          "inputSchema": { "type": "object", "properties": {} } },
    ])
}

async fn call(name: &str, a: &Value) -> Result<String, String> {
    let s = |k: &str| a[k].as_str().map(str::trim).filter(|v| !v.is_empty());
    match name {
        "search_notes" => search(s("query").ok_or("query가 비었어요")?, a["limit"].as_u64().unwrap_or(5).clamp(1, 10) as usize).await,
        "read_note" => read(s("path").ok_or("path가 비었어요")?),
        "list_todos" => {
            let start = match s("start") { Some(d) => date(d)?, None => today() };
            let end = match s("end") { Some(d) => date(d)?, None => start.clone() };
            todos(&start, &end).await
        }
        "add_todo" => {
            let day = match s("date") { Some(d) => date(d)?, None => today() };
            let time = s("time").map(clock).transpose()?;
            let mut until = s("end_date").map(date).transpose()?.filter(|e| *e > day);
            let end_time = s("end_time").map(clock).transpose()?;
            if let (Some(t), Some(et)) = (time.as_deref(), end_time.as_deref()) {
                if until.is_none() && et <= t { until = Some((chrono::NaiveDate::parse_from_str(&day, "%Y-%m-%d").unwrap() + chrono::Duration::days(1)).to_string()); }
                if until.is_none() { until = Some(day.clone()); }
            }
            add(s("title").ok_or("title이 비었어요")?, &day, time.as_deref(), until.as_deref(), end_time.as_deref(), s("calendar")).await
        }
        "delete_todo" => { let c = load()?; crate::mcp_extra::delete_todo(accounts(&c)?, s("id").ok_or("id가 비었어요")?).await }
        "update_todo" => {
            let c = load()?;
            let day = s("date").map(date).transpose()?;
            let time = s("time").map(clock).transpose()?;
            crate::mcp_extra::update_todo(accounts(&c)?, s("id").ok_or("id가 비었어요")?, s("title"), day.as_deref(), time.as_deref()).await
        }
        "complete_todo" => { let c = load()?; crate::mcp_extra::complete_todo(accounts(&c)?, s("id").ok_or("id가 비었어요")?, a["done"].as_bool().unwrap_or(true)).await }
        "quick_memo" => crate::mcp_extra::quick_memo(&load_plain()?.vault_dir, s("text").ok_or("text가 비었어요")?),
        "morning_brief" => { let c = load()?; crate::mcp_extra::morning_brief(accounts(&c)?).await }
        "ledger_month" => crate::mcp_extra::ledger_month(&data_dir(), s("month")),
        "ai_news" => crate::mcp_extra::news(s("query").unwrap_or("")).await,
        "memo_read" => crate::mcp_extra::memo_read(&load_plain()?.vault_dir, s("date").map(date).transpose()?.as_deref()),
        "memo_remove" => crate::mcp_extra::memo_remove(&load_plain()?.vault_dir, s("date").map(date).transpose()?.as_deref(),
            a["index"].as_u64().ok_or("index가 비었어요")? as usize, s("first").ok_or("first가 비었어요")?),
        "ledger_log" => {
            let c = load()?;
            let day = match s("date") { Some(d) => date(d)?, None => today() };
            let st = s("start").map(clock).transpose()?;
            let en = s("end").map(clock).transpose()?;
            crate::mcp_extra::ledger_log(accounts(&c)?, &data_dir(), s("title"), &day, st.as_deref(), en.as_deref()).await
        }
        "study_check" => {
            let c = load_plain()?;
            let dir = c.note_searches.iter().find(|n| n.kind == "curriculum").map(|n| n.dir.clone()).ok_or("Baro에 커리큘럼 검색이 없어요")?;
            crate::mcp_extra::study_check(&dir, s("field"), s("name"), s("state").unwrap_or("완료"))
        }
        "next_study" => {
            let c = load_plain()?;
            let dir = c.note_searches.iter().find(|n| n.kind == "curriculum").map(|n| n.dir.clone()).ok_or("Baro에 커리큘럼 검색이 없어요")?;
            crate::mcp_extra::next_study(&dir)
        }
        _ => Err(format!("모르는 도구: {name}")),
    }
}

fn today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }
fn date(d: &str) -> Result<String, String> {
    chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map(|x| x.to_string()).map_err(|_| format!("날짜는 YYYY-MM-DD로: {d}"))
}
fn clock(t: &str) -> Result<String, String> {
    chrono::NaiveTime::parse_from_str(t, "%H:%M").map(|x| x.format("%H:%M").to_string()).map_err(|_| format!("시각은 HH:MM으로: {t}"))
}

// 비밀번호 모음 폴더 (검색·읽기 모두 제외)
fn skip_dirs(c: &crate::config::Config) -> Vec<String> {
    crate::rag::skip_list(&c.note_searches.iter().filter(|n| n.kind == "passwords").map(|n| n.dir.clone()).collect::<Vec<_>>())
}
// (Vault 경로, 디스크에서 읽을 수 있는지). 디스크가 빠져 있어도 저장된 노트 캐시가 있으면 그걸로 답함
fn vault_dir(c: &crate::config::Config) -> Result<(PathBuf, bool), String> {
    let v = PathBuf::from(&c.vault_dir);
    if v.is_dir() { return Ok((v, true)); }
    if !c.vault_dir.is_empty() && !crate::vault::cached(&v).is_empty() { return Ok((v, false)); }
    Err(format!("Vault를 읽을 수 없어요. 외장 디스크 연결을 확인하세요: {}", c.vault_dir))
}
fn hidden(c: &crate::config::Config, vault: &Path, r: &str) -> bool {
    skip_dirs(c).iter().any(|d| { let d = rel(vault, d); r == d || r.starts_with(&format!("{d}/")) })
}
fn rel(vault: &Path, file: &str) -> String {
    let root: String = format!("{}/", vault.display()).nfc().collect();
    file.nfc().collect::<String>().trim_start_matches(root.as_str()).to_string()
}

async fn search(q: &str, n: usize) -> Result<String, String> {
    let c = load()?;
    let (vault, online) = vault_dir(&c)?;
    let skip = skip_dirs(&c);
    let v = vault.clone();
    let ix = tokio::task::spawn_blocking(move || crate::rag::index(&v, &skip)).await.map_err(|e| e.to_string())?;
    // 뜻 검색: 앱에서 뜻 색인을 만들어 둔 경우에만 (Ollama가 꺼져 있으면 단어 검색만)
    let mut qvec = None;
    if crate::embed::exists() && crate::embed::count() > 0 {
        qvec = crate::embed::embed(c.ollama_url.trim_end_matches('/'), &[q.to_string()]).await.ok().and_then(|mut v| v.pop());
    }
    let hits = crate::rag::rank(&ix, q, qvec.as_deref(), n);
    if hits.is_empty() { return Ok("맞는 노트가 없어요".into()); }
    let mode = format!("{}{}", if qvec.is_some() { "단어+뜻" } else { "단어" },
        if online { "" } else { " · 외장 디스크 분리됨: 저장된 사본에서 찾음 (비밀번호 든 노트·최근 변경 빠질 수 있음)" });
    let body = hits.iter().enumerate()
        .map(|(i, h)| format!("{}. {} — {}\n{}", i + 1, h.title, rel(&vault, &h.file), h.excerpt.trim()))
        .collect::<Vec<_>>().join("\n\n---\n\n");
    Ok(format!("[{mode} 검색 · {}개]\n\n{body}", hits.len()))
}

fn read(path: &str) -> Result<String, String> {
    let c = load()?;
    let (vault, online) = vault_dir(&c)?;
    if !online { return read_cached(&c, &vault, path); }
    let vault = vault.canonicalize().map_err(|e| e.to_string())?;
    let f = vault.join(path.trim_start_matches('/')).canonicalize().map_err(|_| format!("노트가 없어요: {path}"))?;
    if !f.starts_with(&vault) { return Err("Vault 밖의 파일은 읽을 수 없어요".into()); }
    if f.extension().and_then(|e| e.to_str()) != Some("md") { return Err(".md 노트만 읽을 수 있어요".into()); }
    if hidden(&c, &vault, &rel(&vault, &f.to_string_lossy())) { return Err("비밀번호 모음 노트는 읽을 수 없어요".into()); }
    let text = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
    Ok(crate::rag::redact(&text))
}

// 디스크가 빠졌을 때: 저장된 노트 캐시에서 같은 경로의 노트를 찾음
fn read_cached(c: &crate::config::Config, vault: &Path, path: &str) -> Result<String, String> {
    let p = Path::new(path.trim_start_matches('/'));
    if p.components().any(|x| !matches!(x, std::path::Component::Normal(_))) { return Err("Vault 밖의 파일은 읽을 수 없어요".into()); }
    if p.extension().and_then(|e| e.to_str()) != Some("md") { return Err(".md 노트만 읽을 수 있어요".into()); }
    let r: String = p.to_string_lossy().nfc().collect();
    if hidden(c, vault, &r) { return Err("비밀번호 모음 노트는 읽을 수 없어요".into()); }
    let e = crate::vault::cached(vault).into_iter().find(|e| rel(vault, &e.path) == r)
        .ok_or_else(|| format!("외장 디스크가 분리돼 있고 저장된 사본에도 없어요: {path}"))?;
    Ok(format!("(외장 디스크 분리됨: 저장된 사본)\n\n{}", crate::rag::redact(&e.text)))
}

fn accounts(c: &crate::config::Config) -> Result<&[crate::config::NotionAccount], String> {
    if c.notion_accounts.iter().all(|x| x.token.trim().is_empty()) { return Err("Baro에 연결된 노션 계정이 없어요".into()); }
    Ok(&c.notion_accounts)
}

async fn todos(start: &str, end: &str) -> Result<String, String> {
    let c = load()?;
    let (mut ev, errs) = crate::notion::events(accounts(&c)?, start, end).await?;
    ev.sort_by(|a, b| a.start.cmp(&b.start).then(a.title.cmp(&b.title)));
    let mut lines: Vec<String> = ev.iter().map(|e| {
        let when = match &e.end { Some(x) => format!("{} ~ {}", short(&e.start), short(x)), None => short(&e.start) };
        let done = match e.done { Some(true) => "[x] ", Some(false) => "[ ] ", None => "" };
        format!("- {when} {done}{} ({} · {}) id={}", e.title, e.account, e.db, e.id)
    }).collect();
    if lines.is_empty() { lines.push(format!("{start} ~ {end}: 할 일이 없어요")); }
    if !errs.is_empty() { lines.push(format!("\n일부 오류: {}", errs.join(" / "))); }
    Ok(lines.join("\n"))
}
// "2026-11-28T15:00:00.000+09:00" → "2026-11-28 15:00"
fn short(s: &str) -> String { if s.len() >= 16 && s.as_bytes()[10] == b'T' { format!("{} {}", &s[..10], &s[11..16]) } else { s.to_string() } }

async fn add(title: &str, day: &str, time: Option<&str>, until: Option<&str>, end_time: Option<&str>, cal: Option<&str>) -> Result<String, String> {
    let c = load()?;
    let accts = accounts(&c)?;
    let (dbs, errs) = crate::notion::databases(accts).await;
    let db = match cal {
        Some(c) => dbs.iter().find(|d| d.name.contains(c) || d.account.contains(c)).ok_or_else(|| format!("'{c}' 캘린더가 없어요. 있는 것: {}", dbs.iter().map(|d| format!("{} · {}", d.account, d.name)).collect::<Vec<_>>().join(", ")))?,
        None => dbs.first().ok_or_else(|| format!("노션 일정 DB가 없어요 · 통합을 DB에 연결해 주세요 {}", errs.join(" / ")))?,
    };
    let at = |d: &str| match time { Some(t) => format!("{d}T{t}:00{}", chrono::Local::now().format("%:z")), None => d.to_string() };
    let start = at(day);
    let end = until.map(|u| match end_time { Some(et) => format!("{u}T{et}:00{}", chrono::Local::now().format("%:z")), None => at(u) });
    crate::notion::create(accts, db, title, &start, end.as_deref()).await?;
    Ok(format!("노션에 추가했어요: {title} ({}{}{} · {} · {})", day, time.map(|t| format!(" {t}")).unwrap_or_default(),
        match (until, end_time) { (Some(u), Some(et)) if u == day => format!("~{et}"), (Some(u), Some(et)) => format!(" ~ {u} {et}"), (Some(u), None) => format!(" ~ {u}"), _ => String::new() }, db.account, db.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_and_parse() {
        assert_eq!(short("2026-11-28T15:00:00.000+09:00"), "2026-11-28 15:00");
        assert_eq!(short("2026-11-28"), "2026-11-28");
        assert!(date("2026-13-01").is_err());
        assert_eq!(clock("9:05").unwrap(), "09:05");
    }
    #[test]
    fn lists_tools() {
        let t = tools();
        let names: Vec<&str> = t.as_array().unwrap().iter().filter_map(|x| x["name"].as_str()).collect();
        assert_eq!(names, ["search_notes", "read_note", "list_todos", "add_todo", "delete_todo", "update_todo", "complete_todo", "quick_memo", "morning_brief", "ledger_month", "ai_news", "memo_read", "memo_remove", "ledger_log", "study_check", "next_study"]);
    }
}
