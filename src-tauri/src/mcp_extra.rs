// MCP 추가 도구 (헤이 맥 음성 비서용): 빠른 메모, 아침 브리핑, 알바 가계부, 뉴스, 다음 공부
// 모두 기존 기능(wiki·morning·ledger·news, 화면 nextUp 규칙)을 그대로 씀. 메모만 Vault Daily 노트에 쓰고 나머지는 읽기만
use chrono::{Datelike, Duration, Local};
use std::path::Path;

pub fn quick_memo(vault: &str, text: &str) -> Result<String, String> {
    let now = Local::now();
    let f = crate::wiki::append_daily(vault, &now.format("%Y-%m-%d").to_string(), &now.format("%H:%M").to_string(), text)?;
    Ok(format!("오늘 Daily 노트에 메모했어요: {text} ({f})"))
}

pub async fn morning_brief(accts: &[crate::config::NotionAccount]) -> Result<String, String> {
    let today = Local::now().date_naive();
    let from = (today - Duration::days(14)).to_string();
    let (ev, errs) = crate::notion::events(accts, &from, &today.to_string()).await?;
    let (t, late) = crate::morning::pick(&ev, &today.to_string());
    let (name, memo) = crate::morning::summary(&t, &late);
    let mut s = format!("{} ({})\n{memo}", name, today.format("%Y-%m-%d %a"));
    if !errs.is_empty() { s.push_str(&format!("\n일부 오류: {}", errs.join(" / "))); }
    Ok(s)
}

fn won(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    format!("{out}원")
}

pub fn ledger_month(data_dir: &Path, ym: Option<&str>) -> Result<String, String> {
    let now = Local::now().date_naive();
    let ym = match ym { Some(y) => y.to_string(), None => format!("{}-{:02}", now.year(), now.month()) };
    let (y, m) = ym.split_once('-').and_then(|(y, m)| Some((y.parse::<i32>().ok()?, m.parse::<u32>().ok()?))).ok_or("month는 YYYY-MM으로")?;
    let prev = if m == 1 { format!("{}-12", y - 1) } else { format!("{y}-{:02}", m - 1) };
    let line = |label: &str, ym: &str| {
        let (pay, hours, count, no_wage, no_time) = crate::ledger::month_sum(data_dir, ym);
        let mut s = format!("{label}({ym}): {} · {:.1}시간 · 일정 {count}개", won(pay), hours);
        if no_wage > 0 { s.push_str(&format!(" · 시급 없음 {no_wage}개")); }
        if no_time > 0 { s.push_str(&format!(" · 시간 없음 {no_time}개")); }
        s
    };
    Ok(format!("{}\n{}", line("이번 달", &ym), line("지난달", &prev)))
}

pub async fn news(query: &str) -> Result<String, String> {
    let kw = crate::news::keyword(query);
    let items = crate::news::fetch(&kw).await?;
    if items.is_empty() { return Ok("뉴스를 찾지 못했어요".into()); }
    let head = if kw.trim().is_empty() { "주요 뉴스".to_string() } else { format!("'{kw}' 뉴스") };
    let body = items.iter().take(8).enumerate().map(|(i, a)| format!("{}. {} ({} · {})", i + 1, a.title, a.source, a.time)).collect::<Vec<_>>().join("\n");
    Ok(format!("{head} 상위 {}개\n{body}", items.len().min(8)))
}

// ---- 다음 공부: 화면 notes.ts의 nextUp과 같은 규칙 ----
// 분야마다 하나. 학습 중인 개념이 있으면 그것, 없으면 순서상 첫 미완료(복습 필요 제외) 개념 중 선행 개념이 모두 완료인 것
struct Concept { name: String, stage: String, status: String, prereq: Vec<String> }

const FIELDS: &[(&str, usize, &str)] = &[("frontend", 0, "프론트엔드"), ("backend", 1, "백엔드"), ("cs", 2, "CS"), ("security", 3, "보안"), ("ai", 4, "AI")];

// 화면 notes.ts의 hubField와 같은 규칙: 알려진 field 이름 → 머리말 title("경제 커리큘럼" → "경제") → None(파일 이름). 순서는 order가 먼저
fn field_of(text: &str) -> Option<(usize, String)> {
    let fm = text.strip_prefix("---\n")?.split("\n---").next()?;
    let get = |k: &str| fm.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string());
    let known = get("field:").and_then(|v| FIELDS.iter().find(|f| f.0 == v));
    let title = get("title:").map(|t| t.trim_end_matches("커리큘럼").trim().to_string()).filter(|t| !t.is_empty());
    let name = known.map(|f| f.2.to_string()).or(title)?;
    let order = get("order:").and_then(|o| o.parse().ok()).or(known.map(|f| f.1)).unwrap_or(9);
    Some((order, name))
}

fn concepts(text: &str) -> Vec<Concept> {
    let mut out = vec![];
    let (mut inside, mut stage, mut fence) = (false, String::new(), false);
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") { fence = !fence; continue; }
        if fence { continue; }
        if let Some(h) = t.strip_prefix("## ") { inside = h.trim().starts_with("단계별 학습"); continue; }
        if !inside { continue; }
        if let Some(h) = t.strip_prefix("### ") { stage = h.trim().to_string(); continue; }
        let Some(rest) = t.strip_prefix("- [") else { continue };
        let mut ch = rest.chars();
        let (Some(mark), Some(']')) = (ch.next(), ch.next()) else { continue };
        let rest = ch.as_str().trim_start();
        let Some(inner) = rest.strip_prefix("[[") else { continue };
        let Some((link, tail)) = inner.split_once("]]") else { continue };
        let name = link.split('|').nth(1).unwrap_or_else(|| link.split('#').next().unwrap_or(link)).trim().to_string();
        let parts: Vec<&str> = tail.split('·').map(str::trim).filter(|x| !x.is_empty()).collect();
        let status = parts.iter().find(|x| ["학습 전", "학습 중", "복습 필요", "완료"].contains(x)).map(|x| x.to_string())
            .unwrap_or_else(|| if mark != ' ' { "완료".into() } else { "학습 전".into() });
        let prereq = parts.iter().find(|x| x.starts_with("선행")).map(|x| x.trim_start_matches("선행").trim_start_matches(':').trim().to_string()).unwrap_or_default();
        let prereq = prereq.split([',', '，']).map(str::trim).filter(|x| !x.is_empty() && *x != "없음").map(str::to_string).collect();
        out.push(Concept { name, stage: stage.clone(), status, prereq });
    }
    out
}

fn is_hub(text: &str) -> bool {
    text.contains("type: curriculum-hub") || (text.lines().any(|l| l.starts_with("## 단계별 학습")) && text.contains("**단계 상태**:"))
}

pub fn next_study(dir: &str) -> Result<String, String> {
    let d = Path::new(dir);
    if !d.is_dir() { return Err(format!("커리큘럼 폴더를 읽을 수 없어요. 외장 디스크 연결을 확인하세요: {dir}")); }
    let mut hubs: Vec<(usize, String, String)> = vec![];
    for e in std::fs::read_dir(d).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("md") || p.file_name().and_then(|x| x.to_str()).is_some_and(|n| n.starts_with("._")) { continue; }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        if !is_hub(&text) { continue; }
        let (rank, field) = field_of(&text).unwrap_or_else(|| {
            let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            (9, stem.strip_suffix("-Curriculum").filter(|s| !s.is_empty()).unwrap_or(&stem).to_string())
        });
        hubs.push((rank, field, text));
    }
    hubs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut lines = vec![];
    for (_, field, text) in &hubs {
        let list = concepts(text);
        if list.is_empty() { continue; }
        let id = |n: &str| n.split_whitespace().next().unwrap_or("").to_string();
        let status: std::collections::HashMap<String, &str> = list.iter().map(|c| (id(&c.name), c.status.as_str())).collect();
        let open = |c: &Concept| c.prereq.iter().all(|p| status.get(p).is_none_or(|s| *s == "완료"));
        let doing = list.iter().find(|c| c.status == "학습 중");
        let pick = doing.or_else(|| list.iter().find(|c| c.status != "완료" && c.status != "복습 필요" && open(c)));
        let done = list.iter().filter(|c| c.status == "완료").count();
        let Some(c) = pick else { lines.push(format!("- {field}: 모두 완료 ({done}/{})", list.len())); continue };
        let why = if doing.is_some() { "이어서 공부".to_string() } else if c.prereq.is_empty() { "선행 없음".into() } else { format!("선행 {} 완료", c.prereq.join(", ")) };
        lines.push(format!("- {field}: {} ({} · {why}) · 진도 {done}/{}", c.name, c.stage, list.len()));
    }
    if lines.is_empty() { return Ok("커리큘럼 허브를 찾지 못했어요".into()); }
    Ok(format!("다음 공부 (분야마다 하나)\n{}", lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_concepts_and_won() {
        let t = "---\nfield: cs\n---\n## 단계별 학습\n### 1단계\n- [x] [[01-01 CPU|01-01 CPU]] · 필수 · 선행: 없음 · 완료\n- [ ] [[01-02 OS|01-02 OS]] · 필수 · 선행: 01-01 · 학습 전\n## 다른 절\n- [ ] [[X]] · 학습 중\n";
        let c = concepts(t);
        assert_eq!(c.len(), 2);
        assert_eq!(c[1].prereq, vec!["01-01"]);
        assert_eq!(c[0].status, "완료");
        assert_eq!(field_of(t).unwrap().1, "CS");
        assert_eq!(won(1234567), "1,234,567원");
        assert_eq!(won(0), "0원");
    }
}

// ---- 일정 삭제·변경 (헤이 맥이 확인을 받은 뒤 부름). id는 list_todos의 id= ----
async fn find_event(accts: &[crate::config::NotionAccount], id: &str) -> Result<crate::notion::Event, String> {
    let today = Local::now().date_naive();
    let (from, to) = ((today - Duration::days(60)).to_string(), (today + Duration::days(366)).to_string());
    let (ev, _) = crate::notion::events(accts, &from, &to).await?;
    let norm = |s: &str| s.replace('-', "");
    ev.into_iter().find(|e| norm(&e.id) == norm(id)).ok_or_else(|| format!("그 일정을 찾지 못했어요: {id}"))
}

fn short(s: &str) -> String { if s.len() >= 16 && s.as_bytes()[10] == b'T' { format!("{} {}", &s[..10], &s[11..16]) } else { s.to_string() } }

pub async fn delete_todo(accts: &[crate::config::NotionAccount], id: &str) -> Result<String, String> {
    let e = find_event(accts, id).await?;
    crate::notion::trash(accts, &e.account, &e.id, false).await?;
    Ok(format!("노션 휴지통으로 옮겼어요: {} ({})", e.title, short(&e.start)))
}

// 날짜·시각·제목 중 준 것만 바꿈. 기간(끝)이 있으면 같은 길이로 함께 옮김
pub fn moved(start: &str, end: Option<&str>, date: Option<&str>, time: Option<&str>, offset: &str) -> (String, Option<String>) {
    let had_time = start.len() > 10;
    let d = date.unwrap_or(&start[..10.min(start.len())]).to_string();
    let t = time.map(str::to_string).or_else(|| if had_time { start.get(11..16).map(str::to_string) } else { None });
    let new_start = match &t { Some(t) => format!("{d}T{t}:00{offset}"), None => d.clone() };
    let new_end = end.and_then(|e| {
        if had_time && e.len() > 10 && t.is_some() {
            let (a, b) = (chrono::DateTime::parse_from_rfc3339(start).ok()?, chrono::DateTime::parse_from_rfc3339(e).ok()?);
            let ns = chrono::DateTime::parse_from_rfc3339(&new_start).ok()?;
            Some((ns + (b - a)).to_rfc3339_opts(chrono::SecondsFormat::Millis, false))
        } else if !had_time && e.len() == 10 && t.is_none() {
            let (a, b) = (chrono::NaiveDate::parse_from_str(&start[..10], "%Y-%m-%d").ok()?, chrono::NaiveDate::parse_from_str(e, "%Y-%m-%d").ok()?);
            let ns = chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()?;
            Some((ns + (b - a)).to_string())
        } else { None }
    });
    (new_start, new_end)
}

pub async fn update_todo(accts: &[crate::config::NotionAccount], id: &str, title: Option<&str>, date: Option<&str>, time: Option<&str>) -> Result<String, String> {
    if title.is_none() && date.is_none() && time.is_none() { return Err("바꿀 내용(title·date·time)이 없어요".into()); }
    let e = find_event(accts, id).await?;
    let db = crate::notion::find_db(accts, &e.db_id).await?;
    let offset = Local::now().format("%:z").to_string();
    let (start, end) = moved(&e.start, e.end.as_deref(), date, time, &offset);
    let title = title.unwrap_or(&e.title);
    crate::notion::edit(accts, &e.account, &e.id, &db, title, &start, end.as_deref()).await?;
    Ok(format!("바꿨어요: {} ({}) → {} ({})", e.title, short(&e.start), title, short(&start)))
}

#[cfg(test)]
mod move_tests {
    use super::moved;
    #[test]
    fn moves_with_duration() {
        let (s, e) = moved("2026-12-13T23:00:00.000+09:00", Some("2026-12-14T06:00:00.000+09:00"), None, Some("22:00"), "+09:00");
        assert_eq!(s, "2026-12-13T22:00:00+09:00");
        assert_eq!(e.unwrap(), "2026-12-14T05:00:00.000+09:00");
        let (s, e) = moved("2026-12-14", None, Some("2026-12-16"), None, "+09:00");
        assert_eq!((s.as_str(), e), ("2026-12-16", None));
        let (s, e) = moved("2026-12-14", Some("2026-12-15"), Some("2026-12-20"), None, "+09:00");
        assert_eq!((s.as_str(), e.as_deref()), ("2026-12-20", Some("2026-12-21")));
        let (s, _) = moved("2026-12-14", None, None, Some("15:30"), "+09:00");
        assert_eq!(s, "2026-12-14T15:30:00+09:00");
    }
}

// 완료 표시: 노션 DB의 체크박스(done_prop)를 켜거나 끔
pub async fn complete_todo(accts: &[crate::config::NotionAccount], id: &str, done: bool) -> Result<String, String> {
    let e = find_event(accts, id).await?;
    let db = crate::notion::find_db(accts, &e.db_id).await?;
    let prop = db.done_prop.as_deref().ok_or_else(|| format!("'{}' DB에는 완료 체크박스가 없어요", db.name))?;
    crate::notion::set_done(accts, &e.account, &e.id, prop, done).await?;
    Ok(format!("{}: {} ({})", if done { "완료로 표시했어요" } else { "완료를 취소했어요" }, e.title, short(&e.start)))
}

// ---- 1단계 (헤이 맥): 오늘 메모 읽기·지우기, 알바 시간 기록 ----
fn is_log(line: &str) -> bool { line.contains("[[") } // Obsidian 자동 저장 기록은 메모가 아님

pub fn memo_read(vault: &str, date: Option<&str>) -> Result<String, String> {
    let d = date.map(str::to_string).unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string());
    let items: Vec<String> = crate::wiki::daily_items(vault, &d).into_iter().filter(|(_, l)| !is_log(l)).map(|(i, l)| format!("i={i} | {}", l.trim())).collect();
    if items.is_empty() { return Ok(format!("{d}: 메모가 없어요")); }
    Ok(format!("{d} 메모 {}개\n{}", items.len(), items.join("\n")))
}

pub fn memo_remove(vault: &str, date: Option<&str>, index: usize, first: &str) -> Result<String, String> {
    let d = date.map(str::to_string).unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string());
    let (_, removed) = crate::wiki::remove_daily(vault, &d, index, first)?;
    Ok(format!("메모를 지웠어요: {}", removed.trim()))
}

// 알바 시간 기록: 그날 같은 제목 일정이 있으면 가계부에만 넣고, 없으면 시작·끝 시각으로 노션 일정을 만든 뒤 넣음. 시급은 같은 제목의 최근 값
pub async fn ledger_log(accts: &[crate::config::NotionAccount], dir: &Path, title: Option<&str>, date: &str, start: Option<&str>, end: Option<&str>) -> Result<String, String> {
    let title = match title { Some(t) => t.to_string(), None => crate::ledger::last_title(dir).ok_or("알바 이름을 말해 주세요 (가계부가 비어 있어요)")? };
    let wage = crate::ledger::last_wage(dir, &title);
    let (ev, _) = crate::notion::events(accts, date, date).await?;
    let hit = ev.iter().find(|e| e.title.trim() == title && e.start.starts_with(date));
    let tz = Local::now().format("%:z").to_string();
    let (id, s, e, made) = match (hit, start, end) {
        (Some(h), None, None) | (Some(h), _, _) if start.is_none() || end.is_none() || hit.is_some() => (h.id.clone(), h.start.clone(), h.end.clone(), false),
        (_, Some(a), Some(b)) => {
            let day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|e| e.to_string())?;
            let end_day = if b <= a { day + Duration::days(1) } else { day };
            let s = format!("{date}T{a}:00.000{tz}");
            let e = format!("{end_day}T{b}:00.000{tz}");
            let (dbs, errs) = crate::notion::databases(accts).await;
            let db = dbs.first().ok_or_else(|| format!("노션 일정 DB가 없어요 {}", errs.join(" / ")))?;
            let id = crate::notion::create_page(accts, db, &title, &s, Some(&e)).await?;
            (id, s, Some(e), true)
        }
        _ => return Err(format!("{date}에 '{title}' 일정이 없어요. 시작·끝 시각을 같이 말해 주세요")),
    };
    let Some(e_end) = e.clone() else { return Err(format!("'{title}' 일정에 끝 시각이 없어서 일한 시간을 알 수 없어요")) };
    let new = crate::ledger::insert(dir, &id, crate::ledger::Entry { title: title.clone(), start: s.clone(), end: Some(e_end.clone()), wage })?;
    let mins = chrono::DateTime::parse_from_rfc3339(&e_end).ok().zip(chrono::DateTime::parse_from_rfc3339(&s).ok()).map(|(b, a)| (b - a).num_minutes()).unwrap_or(0);
    let pay = wage.map(|w| w as i64 * mins / 60);
    let head = if !new { "이미 가계부에 있어요" } else if made { "일정을 만들고 가계부에 기록했어요" } else { "가계부에 기록했어요" };
    let dur = if mins % 60 > 0 { format!("{}시간 {}분", mins / 60, mins % 60) } else { format!("{}시간", mins / 60) };
    Ok(format!("{head}: {title} {} ~ {} · {dur} · {} · id={id}", short(&s), short(&e_end), pay.map(|p| format!("{p}원")).unwrap_or("시급 없음".into())))
}

// ---- 3단계: 공부 체크. 분야의 '다음 공부'(또는 이름이 맞는 개념)를 완료/학습 중/복습 필요로 표시 (Baro 화면의 상태 바꾸기와 같은 함수) ----
pub fn study_check(dir: &str, field: Option<&str>, name: Option<&str>, state: &str) -> Result<String, String> {
    let d = Path::new(dir);
    let want = field.map(|f| FIELDS.iter().find(|x| x.0 == f.to_lowercase() || x.2 == f).map(|x| x.2.to_string()).unwrap_or(f.to_string()));
    for e in std::fs::read_dir(d).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        let fname = p.file_name().and_then(|x| x.to_str()).unwrap_or("").to_string();
        if p.extension().and_then(|x| x.to_str()) != Some("md") || fname.starts_with("._") { continue; }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        if !is_hub(&text) { continue; }
        let fld = field_of(&text).map(|f| f.1).unwrap_or_default();
        if want.as_ref().is_some_and(|w| *w != fld) { continue; }
        let list = concepts(&text);
        let c = match name {
            Some(n) => list.iter().find(|c| c.name.contains(n)),
            None => {
                let id = |n: &str| n.split_whitespace().next().unwrap_or("").to_string();
                let st: std::collections::HashMap<String, &str> = list.iter().map(|c| (id(&c.name), c.status.as_str())).collect();
                let open = |c: &Concept| c.prereq.iter().all(|p| st.get(p).is_none_or(|s| *s == "완료"));
                list.iter().find(|c| c.status == "학습 중").or_else(|| list.iter().find(|c| c.status != "완료" && c.status != "복습 필요" && open(c)))
            }
        };
        let Some(c) = c else { continue };
        let (i, line) = crate::wiki::task_index_of(&text, &format!("|{}]]", c.name)).or_else(|| crate::wiki::task_index_of(&text, &c.name)).ok_or("허브에서 그 줄을 찾지 못했어요")?;
        crate::wiki::set_task_state(dir, &p.to_string_lossy(), i, &line, state)?;
        return Ok(format!("{fld}: {} → {state}", c.name));
    }
    Err(match (field, name) { (None, None) => "분야나 개념 이름을 알려 주세요".into(), _ => "맞는 개념을 찾지 못했어요".into() })
}
