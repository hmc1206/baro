// 아침 할 일 알림: 다음 날(오늘 아침 전이면 오늘도) 할 일 요약을 Apple "미리 알림"의 "Baro" 목록에 날짜별로 하나씩 미리 넣어 둠
// iCloud로 아이폰에 동기화돼서, Mac이 꺼져 있어도 아침에 아이폰이 알려 줌. 같은 날 것이 있으면 내용만 고치고, 지난 날 것은 완료 처리
use crate::{config, notion, timetree};
use chrono::{Duration as Days, Local, NaiveDate, NaiveDateTime, NaiveTime};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

const LIST: &str = "Baro";
const BACK_DAYS: i64 = 30; // 밀린 일을 찾는 범위 (바탕화면 할 일 보드와 같음)

#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub time: Option<String>, pub title: String, pub id: String, pub account: String, pub note: Option<String> }

fn day_of(s: &str) -> &str { s.get(..10).unwrap_or(s) }

// 그날 할 일 (그날에 걸친 일정 중 완료 안 한 것) + 밀린 일 (그날 전에 끝났는데 완료 안 한 것). 시작 순
pub fn pick(events: &[notion::Event], day: &str) -> (Vec<Item>, Vec<Item>) {
    let mut sorted: Vec<&notion::Event> = events.iter().collect();
    sorted.sort_by(|a, b| a.start.cmp(&b.start).then(a.title.cmp(&b.title)));
    let (mut today, mut late) = (vec![], vec![]);
    for e in sorted {
        let (s, end) = (day_of(&e.start), day_of(e.end.as_deref().unwrap_or(&e.start)));
        let title = e.title.trim().to_string();
        if title.is_empty() { continue; }
        if end < day {
            if e.done == Some(false) { late.push(Item { time: None, title, id: e.id.clone(), account: e.account.clone(), note: None }); }
        } else if s <= day && e.done != Some(true) {
            // 여러 날 일정이 이어지는 날에는 시각 없이
            let time = if s == day && e.start.len() > 10 { e.start.get(11..16).map(str::to_string) } else { None };
            today.push(Item { time, title, id: e.id.clone(), account: e.account.clone(), note: None });
        }
    }
    (today, late)
}

// 세부사항(노션 본문)의 첫 줄만 짧게. 목록 기호·체크박스·제목 기호는 떼고 40자까지
pub fn first_line(text: &str) -> Option<String> {
    let line = text.lines().map(|l| {
        let mut l = l.trim();
        for m in ["- [ ]", "- [x]", "[ ]", "[x]", "-", "*", "•"] { if let Some(r) = l.strip_prefix(m) { l = r.trim_start(); break; } }
        l.trim_start_matches('#').trim()
    }).find(|l| !l.is_empty())?;
    let short: String = line.chars().take(40).collect();
    Some(if line.chars().count() > 40 { format!("{short}…") } else { short })
}

fn line(head: String, i: &Item) -> String {
    match &i.note { Some(n) => format!("{head} — {n}"), None => head }
}

// (알림 이름, 메모). 한 줄에 하나: "• 12:00 제목 — 세부사항 첫 줄" / "• (밀림) 제목"
pub fn summary(today: &[Item], late: &[Item]) -> (String, String) {
    let name = format!("오늘 할 일 {} · 밀린 일 {}", today.len(), late.len());
    let mut lines: Vec<String> = today.iter().map(|i| match &i.time {
        Some(t) => line(format!("• {t} {}", i.title), i),
        None => line(format!("• {}", i.title), i),
    }).collect();
    lines.extend(late.iter().map(|i| line(format!("• (밀림) {}", i.title), i)));
    if lines.is_empty() { lines.push("• 오늘 할 일이 없어요".into()); }
    (name, lines.join("\n"))
}

// "08:00" → 시각. 형식이 틀리면 08:00
// "7:5" → "07:05". 시각이 아니면 None (설정 화면에서 받은 값 검사)
pub fn clean_time(s: &str) -> Option<String> {
    let mut p = s.trim().split(':');
    let h = p.next()?.trim().parse::<u32>().ok()?;
    let m = p.next()?.trim().parse::<u32>().ok()?;
    (p.next().is_none() && h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

pub fn parse_time(s: &str) -> NaiveTime {
    let mut p = s.trim().split(':');
    let h = p.next().and_then(|x| x.trim().parse::<u32>().ok());
    let m = p.next().and_then(|x| x.trim().parse::<u32>().ok()).unwrap_or(0);
    h.and_then(|h| NaiveTime::from_hms_opt(h, m, 0)).unwrap_or_else(|| NaiveTime::from_hms_opt(8, 0, 0).unwrap_or_default())
}

// 알림을 넣어 둘 날: 내일은 늘, 오늘은 오늘 아침 시각이 아직 안 지났을 때만
pub fn targets(now: NaiveDateTime, at: NaiveTime) -> Vec<NaiveDate> {
    let today = now.date();
    let mut v = vec![];
    if now.time() < at { v.push(today); }
    v.push(today + Days::days(1));
    v
}

// 미리 알림에 넣는 AppleScript. 값은 전부 인자(argv)로 받아서 따옴표·줄바꿈을 이스케이프할 필요가 없음
// argv: 목록 이름, 오늘 y m d, 그 뒤로 날마다 [y m d 초 만들기(1/0) 이름 메모]
const SCRIPT: &str = r#"
on mk(y, m, d, s)
  set dt to current date
  set day of dt to 1
  set year of dt to y
  set month of dt to m
  set day of dt to d
  set time of dt to s
  return dt
end mk
on run argv
  set listName to item 1 of argv
  tell application "Reminders"
    if not (exists list listName) then make new list with properties {name:listName}
    set l to list listName
    set t0 to my mk((item 2 of argv) as integer, (item 3 of argv) as integer, (item 4 of argv) as integer, 0)
    -- 지난 날 알림은 완료 처리
    repeat with r in (reminders of l whose completed is false and remind me date < t0)
      set completed of r to true
    end repeat
    set i to 5
    repeat while i + 6 <= (count of argv)
      set y to (item i of argv) as integer
      set m to (item (i + 1) of argv) as integer
      set d to (item (i + 2) of argv) as integer
      set s to (item (i + 3) of argv) as integer
      set doCreate to (item (i + 4) of argv) is "1"
      set rName to item (i + 5) of argv
      set rBody to item (i + 6) of argv
      set i to i + 7
      set d0 to my mk(y, m, d, 0)
      set d1 to d0 + 86400
      set found to (reminders of l whose remind me date ≥ d0 and remind me date < d1)
      if (count of found) > 0 then
        -- 이미 있으면 내용만 (사용자가 완료한 것은 건드리지 않음). 중복은 지움
        set rem to item 1 of found
        if completed of rem is false then
          set name of rem to rName
          set body of rem to rBody
          set remind me date of rem to my mk(y, m, d, s)
        end if
        repeat with k from 2 to (count of found)
          delete (item k of found)
        end repeat
      else if doCreate then
        make new reminder at end of reminders of l with properties {name:rName, body:rBody, remind me date:my mk(y, m, d, s)}
      end if
    end repeat
  end tell
end run
"#;

// 하루치 [y m d 초 만들기 이름 메모]
fn day_args(day: NaiveDate, at: NaiveTime, today: &[Item], late: &[Item]) -> Vec<String> {
    use chrono::{Datelike, Timelike};
    let (name, body) = summary(today, late);
    let secs = at.num_seconds_from_midnight();
    let create = !(today.is_empty() && late.is_empty());
    vec![day.year().to_string(), day.month().to_string(), day.day().to_string(), secs.to_string(), if create { "1" } else { "0" }.into(), name, body]
}

pub fn script_args(now: NaiveDate, days: &[Vec<String>]) -> Vec<String> {
    use chrono::Datelike;
    let mut a = vec![LIST.to_string(), now.year().to_string(), now.month().to_string(), now.day().to_string()];
    for d in days { a.extend(d.iter().cloned()); }
    a
}

async fn osascript(args: Vec<String>) -> Result<(), String> {
    let mut cmd = tokio::process::Command::new("osascript");
    cmd.arg("-e").arg(SCRIPT).args(&args).kill_on_drop(true);
    // 첫 실행에 자동화 권한 창이 뜨면 사용자가 누를 때까지 기다리니, 넉넉히 기다리다 포기
    let out = tokio::time::timeout(Duration::from_secs(120), cmd.output()).await
        .map_err(|_| "미리 알림 응답 없음 (macOS 자동화 권한 창을 확인하세요)".to_string())?
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

// 마지막으로 넣은 내용 (같으면 다시 쓰지 않음 → iCloud 동기화 덜 일어남). 앱을 다시 켜면 비워짐
static LAST: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static DIRTY: AtomicBool = AtomicBool::new(false);
static POKED: AtomicI64 = AtomicI64::new(0);

// 할 일이 바뀌었으니 곧 다시 갱신 (노션 할 일 추가·수정·완료·삭제 뒤에 부름)
pub fn poke() { POKED.store(Local::now().timestamp(), Ordering::Relaxed); DIRTY.store(true, Ordering::Relaxed); }

async fn refresh(app: &AppHandle) -> Result<(), String> {
    let c = config::load(&crate::config_file(app))?;
    if !c.morning_reminder { return Ok(()); }
    let at = parse_time(&c.morning_time);
    let now = Local::now().naive_local();
    let days = targets(now, at);
    let (start, end) = ((now.date() - Days::days(BACK_DAYS)).to_string(), days.last().copied().unwrap_or(now.date()).to_string());
    let has_notion = c.notion_accounts.iter().any(|x| !x.token.trim().is_empty());
    if !has_notion && !timetree::configured(&c.timetree_accounts) { return Ok(()); }
    let mut events = vec![];
    let mut errs = vec![];
    if has_notion {
        match notion::events(&c.notion_accounts, &start, &end).await {
            Ok((e, e1)) => { events = e; errs = e1; }
            Err(e) => errs.push(e),
        }
    }
    let (tt, terrs) = timetree::events(&c.timetree_accounts, &crate::data_dir(app).join("timetree.json"), &start, &end).await;
    events.extend(tt);
    // 읽기에 실패했는데 일부만 보고 "할 일 없음"으로 덮어쓰지 않도록
    if !terrs.is_empty() && events.is_empty() { errs.extend(terrs); }
    if !errs.is_empty() { return Err(format!("할 일을 다 읽지 못해 미리 알림을 건드리지 않았어요 ({})", errs.join(" / "))); }
    let mut picked: Vec<(Vec<Item>, Vec<Item>)> = days.iter().map(|d| pick(&events, &d.to_string())).collect();
    // 노션 할 일은 세부사항 첫 줄을 붙임 (못 읽으면 제목만)
    let notion_names: Vec<&str> = c.notion_accounts.iter().map(|a| a.name.as_str()).collect();
    let mut want: Vec<(String, String)> = picked.iter().flat_map(|(t, l)| t.iter().chain(l))
        .filter(|i| notion_names.contains(&i.account.as_str())).map(|i| (i.account.clone(), i.id.clone())).collect();
    want.sort(); want.dedup();
    let accts = &c.notion_accounts;
    let notes: HashMap<String, String> = futures_util::stream::iter(want)
        .map(|(a, id)| async move { let t = notion::page_text(accts, &a, &id).await.ok(); (id, t.and_then(|t| first_line(&t.text))) })
        .buffer_unordered(3).filter_map(|(id, n)| async move { n.map(|n| (id, n)) }).collect().await;
    for (t, l) in &mut picked { for i in t.iter_mut().chain(l.iter_mut()) { i.note = notes.get(&i.id).cloned(); } }
    let mut rows = vec![];
    let mut keys = vec![];
    for (d, (today, late)) in days.iter().zip(&picked) {
        let row = day_args(*d, at, today, late);
        keys.push((d.to_string(), row.join("\u{1}")));
        rows.push(row);
    }
    let same = { let l = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner); l.as_ref().is_some_and(|m| keys.iter().all(|(k, v)| m.get(k) == Some(v))) };
    if same && LAST_DAY.load(Ordering::Relaxed) == day_no(now.date()) { return Ok(()); }
    osascript(script_args(now.date(), &rows)).await?;
    *LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(keys.into_iter().collect());
    LAST_DAY.store(day_no(now.date()), Ordering::Relaxed);
    Ok(())
}

static LAST_DAY: AtomicI64 = AtomicI64::new(0);
fn day_no(d: NaiveDate) -> i64 { i64::from(chrono::Datelike::num_days_from_ce(&d)) }

// 앱을 켠 뒤 잠깐 있다가 한 번, 그 뒤로 30분마다(실패하면 2분 뒤). 할 일이 바뀌면(poke) 몇 초 뒤에 바로
// 잠자기에서 막 깨어난 직후(Power Nap 포함)는 네트워크가 아직 없어 노션 읽기가 실패하므로 30초 기다렸다가
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(25)).await;
        let (mut last, mut gap) = (0_i64, 1800_i64);
        let mut tick = Local::now().timestamp();
        loop {
            let now = Local::now().timestamp();
            if just_woke(tick, now) { tick = now; tokio::time::sleep(Duration::from_secs(WAKE_WAIT)).await; continue; }
            tick = now;
            let poked = DIRTY.load(Ordering::Relaxed) && now - POKED.load(Ordering::Relaxed) >= 8;
            if last == 0 || poked || now - last >= gap {
                DIRTY.store(false, Ordering::Relaxed);
                last = now;
                gap = match refresh(&app).await {
                    Ok(()) => 1800,
                    Err(e) => { crate::log::write(&format!("아침 할 일 알림 실패: {e}")); 120 }
                };
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

const WAKE_WAIT: u64 = 30;
// 5초마다 도는데 1분 넘게 지나 있으면 그동안 잠들어 있었던 것
fn just_woke(prev: i64, now: i64) -> bool { now - prev > 60 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_time_checks_and_pads() {
        assert_eq!(clean_time("7:5").as_deref(), Some("07:05"));
        assert_eq!(clean_time(" 08:30 ").as_deref(), Some("08:30"));
        assert_eq!(clean_time("24:00"), None);
        assert_eq!(clean_time("8"), None);
        assert_eq!(clean_time("아침"), None);
    }
    fn ev(title: &str, start: &str, end: Option<&str>, done: Option<bool>) -> notion::Event {
        notion::Event { id: title.into(), title: title.into(), start: start.into(), end: end.map(Into::into), done, url: String::new(),
            account: String::new(), color: String::new(), db: String::new(), db_id: String::new() }
    }
    fn it(time: Option<&str>, title: &str) -> Item { Item { time: time.map(Into::into), title: title.into(), id: title.into(), account: String::new(), note: None } }

    #[test]
    fn notices_waking_from_sleep() {
        assert!(!just_woke(100, 105));
        assert!(!just_woke(100, 135)); // 깨어난 뒤 30초 기다린 다음 바퀴는 바로 실행
        assert!(just_woke(100, 100 + 15 * 60));
    }

    #[test]
    fn picks_day_and_late_like_the_board() {
        let list = vec![
            ev("점심", "2026-12-06T12:00:00.000+09:00", None, None),
            ev("과제", "2026-12-06", None, Some(false)),
            ev("끝낸 일", "2026-12-06", None, Some(true)),
            ev("밀린 일", "2026-12-01", None, Some(false)),
            ev("끝낸 옛 일", "2026-12-01", None, Some(true)),
            ev("지난 일정", "2026-12-02T09:00:00.000+09:00", None, None),
            ev("긴 일정", "2026-12-04T10:00:00.000+09:00", Some("2026-12-08T11:00:00.000+09:00"), Some(false)),
            ev("내일모레", "2026-12-07", None, Some(false)),
        ];
        let (today, late) = pick(&list, "2026-12-06");
        assert_eq!(today, vec![it(None, "긴 일정"), it(None, "과제"), it(Some("12:00"), "점심")]);
        assert_eq!(late, vec![it(None, "밀린 일")]);
    }

    #[test]
    fn summary_lines() {
        let (name, body) = summary(&[it(Some("12:00"), "점심"), it(None, "과제")], &[it(None, "밀린 일")]);
        assert_eq!(name, "오늘 할 일 2 · 밀린 일 1");
        assert_eq!(body, "• 12:00 점심\n• 과제\n• (밀림) 밀린 일");
        let mut noted = it(Some("09:00"), "회의");
        noted.note = Some("3층 회의실".into());
        assert_eq!(summary(&[noted], &[]).1, "• 09:00 회의 — 3층 회의실");
        let (name, body) = summary(&[], &[]);
        assert_eq!(name, "오늘 할 일 0 · 밀린 일 0");
        assert_eq!(body, "• 오늘 할 일이 없어요");
    }

    #[test]
    fn note_is_first_short_line() {
        assert_eq!(first_line("\n  \n- [ ] 자료 챙기기\n둘째 줄"), Some("자료 챙기기".into()));
        assert_eq!(first_line("## 준비물"), Some("준비물".into()));
        assert_eq!(first_line("  \n"), None);
        assert_eq!(first_line(&"가".repeat(50)), Some(format!("{}…", "가".repeat(40))));
    }

    #[test]
    fn time_parsing_falls_back() {
        assert_eq!(parse_time("07:30"), NaiveTime::from_hms_opt(7, 30, 0).unwrap());
        assert_eq!(parse_time(" 9 "), NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        assert_eq!(parse_time("abc"), NaiveTime::from_hms_opt(8, 0, 0).unwrap());
        assert_eq!(parse_time("25:00"), NaiveTime::from_hms_opt(8, 0, 0).unwrap());
    }

    #[test]
    fn targets_skip_today_after_morning() {
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let at = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        let t = |h| d("2026-12-31").and_hms_opt(h, 0, 0).unwrap();
        assert_eq!(targets(t(7), at), vec![d("2026-12-31"), d("2027-01-01")]);
        assert_eq!(targets(t(9), at), vec![d("2027-01-01")]);
    }

    #[test]
    fn args_pass_text_untouched() {
        let at = NaiveTime::from_hms_opt(8, 0, 0).unwrap();
        let row = day_args(NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(), at, &[it(None, "\"따옴표\" \\ 와 줄\n바꿈")], &[]);
        assert_eq!(&row[..5], ["2026", "12", "6", "28800", "1"]);
        assert!(row[6].contains("\"따옴표\" \\ 와 줄\n바꿈"));
        let none = day_args(NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(), at, &[], &[]);
        assert_eq!(none[4], "0");
        assert_eq!(script_args(NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(), &[row])[..4], ["Baro", "2026", "12", "5"]);
    }
}
