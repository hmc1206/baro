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

fn field_of(text: &str) -> Option<(usize, String)> {
    let fm = text.strip_prefix("---\n")?.split("\n---").next()?;
    let v = fm.lines().find_map(|l| l.strip_prefix("field:"))?.trim().trim_matches('"').to_string();
    FIELDS.iter().find(|f| f.0 == v).map(|f| (f.1, f.2.to_string())).or(Some((9, v)))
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
        let (rank, field) = field_of(&text).unwrap_or((9, p.file_stem().unwrap_or_default().to_string_lossy().into_owned()));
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
