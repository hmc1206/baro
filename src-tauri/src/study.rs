// 내 공부 노트: 커리큘럼 노트에 직접 쓰지 않고, 개념마다 파트(노트별 검증·말로 설명·독립 재현·배운 점…)별로 노트 하나씩
// 위치: 02_Knowledge/Study-Notes/<분야>/<개념 노트 이름>/<개념 노트 이름> <파트>.md  (처음 적을 때 만듦)
// 기록은 "### 파트" 칸에 쌓아서 지우기·고치기·되돌리기는 wiki.rs의 기록 함수를 그대로 씀
use crate::wiki;
use serde::Serialize;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

#[derive(Serialize, Debug, PartialEq)]
pub struct Part { pub part: String, pub file: String, pub body: String }

fn nfc(s: &str) -> String { s.nfc().collect() }
fn stem(f: &Path) -> String { nfc(&f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()) }

// 분야: 02_Knowledge/Curriculum/<분야>/… 또는 02_Knowledge/<분야>/…
fn folder(vault: &Path, concept: &Path) -> Result<PathBuf, String> {
    let v = vault.canonicalize().map_err(|e| format!("Vault를 찾을 수 없어요: {e}"))?;
    let rel = concept.strip_prefix(&v).map_err(|_| "Vault 밖의 노트예요.")?;
    let dirs: Vec<String> = rel.parent().into_iter().flat_map(|p| p.iter()).map(|c| nfc(&c.to_string_lossy()))
        .filter(|c| c != "02_Knowledge" && c != "Curriculum").collect();
    let base = v.join("02_Knowledge").join("Study-Notes");
    Ok(match dirs.first() { Some(a) => base.join(a), None => base }.join(stem(concept)))
}

// 머리말의 "key: 값" (따옴표는 벗김)
fn meta(text: &str, key: &str) -> Option<String> {
    let head = text.strip_prefix("---\n")?.split("\n---").next()?;
    head.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .map(|v| nfc(v.trim().trim_matches('"')))
}

fn parts_in(dir: &Path) -> Vec<Part> {
    let mut out: Vec<Part> = std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .filter_map(|p| {
            let body = std::fs::read_to_string(&p).ok()?;
            Some(Part { part: meta(&body, "part")?, file: p.to_string_lossy().into_owned(), body })
        }).collect();
    out.sort_by(|a, b| a.file.cmp(&b.file)); // 같은 파트가 둘이면 늘 같은 것을 씀
    out
}

// 이 개념에 만들어진 내 노트들
pub fn list(vault: &str, concept: &str) -> Result<Vec<Part>, String> {
    let c = wiki::inside(vault, concept)?;
    Ok(parts_in(&folder(Path::new(vault), &c)?))
}

// 파트 노트 경로. 없으면 만듦
pub fn ensure(vault: &str, concept: &str, title: &str, part: &str, date: &str) -> Result<String, String> {
    let c = wiki::inside(vault, concept)?;
    let part = nfc(wiki::record_section(part)?.trim());
    if !wiki::is_date(date) { return Err("날짜 형식이 잘못됐어요.".into()); }
    let dir = folder(Path::new(vault), &c)?;
    if let Some(p) = parts_in(&dir).into_iter().find(|p| p.part == part) { return Ok(p.file); }
    std::fs::create_dir_all(&dir).map_err(|e| format!("공부 노트 폴더를 만들지 못했어요: {e}"))?;
    let name = stem(&c);
    let safe: String = part.chars().map(|x| if "/\\:*?\"<>|#^[]".contains(x) { '-' } else { x }).collect();
    let f = dir.join(format!("{name} {safe}.md"));
    if f.exists() { return Err(format!("같은 이름의 노트가 있는데 머리말에 part: {part} 가 없어요: {}", f.display())); }
    let title = title.replace(['\n', '[', ']', '|'], " ");
    let title = title.trim();
    let area = nfc(&dir.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let text = format!("---\ncreated: {date}\ntype: study-note\nconcept: \"[[{name}]]\"\npart: {}\narea: {}\ntags: [study]\nsource: baro\n---\n\n# {title} · {part}\n\n개념 노트: [[{name}|{title}]]\n\n### {part}\n",
        wiki::yaml_quote(&part), wiki::yaml_quote(&area));
    wiki::write_atomic(&f, &text)?;
    Ok(f.to_string_lossy().into_owned())
}

pub fn add(vault: &str, concept: &str, title: &str, part: &str, date: &str, block: &str) -> Result<String, String> {
    if block.trim().is_empty() { return Err("기록할 내용이 없어요.".into()); }
    let f = ensure(vault, concept, title, part, date)?;
    wiki::add_record(vault, &f, part, block)?;
    Ok(f)
}

// 완료 기준 증거: 글은 파트 노트에, 커리큘럼 노트에는 체크와 그 노트 링크 한 줄만 (이미 링크가 있으면 체크만)
#[allow(clippy::too_many_arguments)]
pub fn add_evidence(vault: &str, concept: &str, title: &str, part: &str, date: &str, block: &str, index: usize, text: &str, field: Option<&str>) -> Result<String, String> {
    // 커리큘럼 노트가 바뀌어 기준을 못 찾으면 아무것도 쓰지 않게 먼저 확인
    wiki::link_evidence(vault, concept, index, text, date, "확인", field, true)?;
    let f = add(vault, concept, title, part, date, block)?;
    wiki::link_evidence(vault, concept, index, text, date, &stem(Path::new(&f)), field, false)?;
    Ok(f)
}

// 사진을 못 찾을 때 볼 폴더: 옮겨 온 기록의 사진은 개념 노트 옆 attachments에 그대로 있음
pub fn concept_dir(vault: &str, note: &str) -> Option<PathBuf> {
    let f = wiki::inside(vault, note).ok()?;
    let link = meta(&std::fs::read_to_string(f).ok()?, "concept")?;
    let name = link.trim_matches(['[', ']']).to_string();
    let dir = Path::new(vault).join("02_Knowledge");
    wiki::named(&dir.to_string_lossy(), vault, &[name]).first().and_then(|n| Path::new(&n.file).parent().map(Path::to_path_buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOTE: &str = "---\ntype: concept\nevidence: []\n---\n\n# HTTP\n\n## Explain · 학습 완료 기준\n- [ ] **노트별 검증**: 하나\n- [ ] **독립 재현**: 둘\n\n## 관련\n- [[목차]]\n";

    fn vault(name: &str) -> (String, String) {
        let v = std::env::temp_dir().join(format!("baro-study-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&v);
        let d = v.join("02_Knowledge/Curriculum/Frontend/02-concepts/P01");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("P01-004-http.md"), NOTE).unwrap();
        let v = v.canonicalize().unwrap();
        (v.to_string_lossy().into_owned(), v.join("02_Knowledge/Curriculum/Frontend/02-concepts/P01/P01-004-http.md").to_string_lossy().into_owned())
    }

    #[test]
    fn one_note_per_part() {
        let (v, c) = vault("part");
        assert_eq!(list(&v, &c).unwrap(), vec![]);
        let a = add(&v, &c, "HTTP 요청", "배운 점", "2026-12-27", "- 하나").unwrap();
        assert!(a.ends_with("/02_Knowledge/Study-Notes/Frontend/P01-004-http/P01-004-http 배운 점.md"), "{a}");
        assert_eq!(add(&v, &c, "HTTP 요청", "배운 점", "2026-12-28", "- 둘\n  \n  이어서").unwrap(), a);
        assert_ne!(add(&v, &c, "HTTP 요청", "막힌 점과 해결", "2026-12-28", "- 셋").unwrap(), a);
        let t = std::fs::read_to_string(&a).unwrap();
        assert!(t.contains("개념 노트: [[P01-004-http|HTTP 요청]]") && t.ends_with("### 배운 점\n- 하나\n- 둘\n  \n  이어서\n"), "{t}");
        assert_eq!(list(&v, &c).unwrap().len(), 2);
        assert_eq!(std::fs::read_to_string(&c).unwrap(), NOTE); // 커리큘럼 노트는 그대로
        // 빈 줄이 있는 기록도 한 항목으로 지움
        let (_, gone) = wiki::remove_record(&v, &a, "배운 점", 1, "- 둘").unwrap();
        assert_eq!(gone, "- 둘\n  \n  이어서");
        // 노트 이름을 바꿔도 같은 파트 노트를 씀
        let b = a.replace("P01-004-http 배운 점.md", "내가 바꾼 이름.md");
        std::fs::rename(&a, &b).unwrap();
        assert_eq!(add(&v, &c, "HTTP 요청", "배운 점", "2026-12-29", "- 넷").unwrap(), b);
        std::fs::remove_dir_all(v).unwrap();
    }

    #[test]
    fn evidence_leaves_only_link() {
        let (v, c) = vault("ev");
        let run = |i, text, part, date, b| add_evidence(&v, &c, "HTTP", part, date, b, i, text, (i == 1).then_some(part));
        let f = run(1, "**독립 재현**: 둘", "독립 재현", "2026-12-27", "- 2026-12-27 해 봄").unwrap();
        run(1, "**독립 재현**: 둘", "독립 재현", "2026-12-28", "- 2026-12-28 또 해 봄").unwrap();
        let t = std::fs::read_to_string(&c).unwrap();
        assert!(t.contains("- [ ] **노트별 검증**: 하나\n- [x] **독립 재현**: 둘\n  - 2026-12-27 [[P01-004-http 독립 재현]]\n\n## 관련"), "{t}");
        assert_eq!(t.matches("[[P01-004-http 독립 재현]]").count(), 2); // 머리말 evidence와 기준 아래 한 번씩
        assert!(std::fs::read_to_string(&f).unwrap().ends_with("- 2026-12-27 해 봄\n- 2026-12-28 또 해 봄\n"));
        // 기준 글이 바뀌었으면 노트도 만들지 않음
        assert!(run(0, "바뀐 글", "노트별 검증", "2026-12-27", "- x").is_err());
        assert_eq!(list(&v, &c).unwrap().len(), 1);
        std::fs::remove_dir_all(v).unwrap();
    }
}
