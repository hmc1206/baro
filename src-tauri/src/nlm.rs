// NotebookLM 자료: 노트 검색에서 고른 노트들을
//  ① NotebookLM에 올릴 소스 묶음 .md로 합치고, ② NotebookLM에서 만든 결과(복사한 글)나 ③ Baro AI가 만든 학습 자료를
// Vault의 NotebookLM 폴더(기본 00_Inbox/NotebookLM)에 프론트매터·원본 링크가 달린 .md로 저장
// NotebookLM은 개인 계정용 공개 API가 없어 직접 제어하지 않음 (파일을 올리고 결과를 복사해 오는 흐름)
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

pub const DEFAULT_DIR: &str = "00_Inbox/NotebookLM";

// 고른 노트 하나: Vault 기준 경로(.md 포함), 이름(파일명), 본문(머리말 뺌)
#[derive(Debug)]
pub struct Source { pub rel: String, pub name: String, pub body: String }

// 저장 폴더: 설정의 notebooklm_dir (비면 Vault/00_Inbox/NotebookLM). 상대 경로는 Vault 기준
pub fn out_dir(vault: &Path, setting: &str) -> PathBuf {
    let s = setting.trim();
    if s.is_empty() { vault.join(DEFAULT_DIR) } else if Path::new(s).is_absolute() { PathBuf::from(s) } else { vault.join(s) }
}

// 고른 노트 읽기: Vault 안의 .md만, 비밀번호 모음 폴더 제외, UTF-8. 0개면 오류
pub fn read_sources(vault: &Path, files: &[String], skip: &[String]) -> Result<Vec<Source>, String> {
    if files.is_empty() { return Err("고른 노트가 없어요 · 노트 검색에서 ⌘J로 담아 주세요".into()); }
    let root = vault.canonicalize().map_err(|_| format!("Vault를 읽을 수 없어요. 외장 디스크 연결을 확인하세요: {}", vault.display()))?;
    let mut out: Vec<Source> = vec![];
    for f in files {
        let p = Path::new(f);
        let p = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
        let real = p.canonicalize().map_err(|_| format!("노트가 없어요: {f}"))?;
        if !real.starts_with(&root) { return Err(format!("Vault 밖의 파일이에요: {f}")); }
        if real.extension().and_then(|e| e.to_str()) != Some("md") { return Err(format!(".md 노트만 쓸 수 있어요: {f}")); }
        let rel: String = real.strip_prefix(&root).unwrap_or(&real).to_string_lossy().nfc().collect();
        if skip.iter().any(|d| { let d: String = d.trim_start_matches(&format!("{}/", root.display())).nfc().collect(); rel == d || rel.starts_with(&format!("{d}/")) }) {
            return Err(format!("비밀번호 모음 노트는 쓸 수 없어요: {rel}"));
        }
        if out.iter().any(|s| s.rel == rel) { continue; } // 같은 노트를 두 번 고른 경우
        let raw = std::fs::read(&real).map_err(|e| format!("{rel}: {e}"))?;
        let text = String::from_utf8(raw).map_err(|_| format!("UTF-8 글이 아니에요: {rel}"))?;
        let stem: String = real.file_stem().map(|s| s.to_string_lossy().nfc().collect()).unwrap_or_else(|| rel.clone());
        let name = display_name(&text).unwrap_or(stem);
        out.push(Source { rel, name, body: crate::rag::redact(strip_front(&text).trim()) });
    }
    Ok(out)
}

// 보여 줄 이름: 머리말 title·name → 첫 # 제목 (없으면 파일명). SKILL.md처럼 파일명이 같은 노트를 구분하려고
pub fn display_name(text: &str) -> Option<String> {
    let t = text.trim_start_matches('\u{feff}');
    let front_end = t.strip_prefix("---\n").and_then(|r| r.find("\n---").map(|e| &r[..e]));
    let unq = |v: &str| v.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_string();
    if let Some(f) = front_end {
        for key in ["title:", "name:"] {
            if let Some(v) = f.lines().find_map(|l| l.strip_prefix(key)).map(unq).filter(|v| !v.is_empty()) { return Some(v.nfc().collect()); }
        }
    }
    strip_front(t).lines().find_map(|l| l.strip_prefix("# ")).map(unq).filter(|v| !v.is_empty()).map(|v| v.nfc().collect())
}

// 맨 위 YAML 머리말(--- … ---) 빼기
pub fn strip_front(text: &str) -> &str {
    let t = text.trim_start_matches('\u{feff}');
    if let Some(rest) = t.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            let after = &rest[end + 4..];
            return after.strip_prefix('\n').unwrap_or(after);
        }
    }
    t
}

// 파일명에 쓸 주제: 쓸 수 없는 기호(/ \ : * ? " < > | # ^ [ ])와 줄바꿈을 빼고, 공백은 -, 40자까지, NFC
pub fn file_topic(topic: &str) -> String {
    let clean: String = topic.nfc().map(|c| if "/\\:*?\"<>|#^[]".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let short: String = clean.split_whitespace().collect::<Vec<_>>().join("-").chars().take(40).collect();
    let short = short.trim_matches(|c| c == '-' || c == '.').to_string();
    if short.is_empty() { "노트묶음".into() } else { short }
}

// 위키링크: 경로에서 .md를 빼고 이름을 별칭으로 ([[폴더/노트|노트]])
fn link(s: &Source) -> String { format!("[[{}|{}]]", s.rel.trim_end_matches(".md"), s.name) }

fn yaml_str(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")) }

// 머리말: title, created, type, source_files, tags
pub fn front(title: &str, date: &str, kind: &str, sources: &[Source]) -> String {
    let files: String = sources.iter().map(|s| format!("\n  - {}", yaml_str(&s.rel))).collect();
    format!("---\ntitle: {}\ncreated: {date}\ntype: {kind}\nsource_files:{files}\ntags: [notebooklm, baro]\nsource: baro\n---\n", yaml_str(title))
}

fn sources_list(sources: &[Source]) -> String {
    sources.iter().enumerate().map(|(i, s)| format!("{}. {}", i + 1, link(s))).collect::<Vec<_>>().join("\n")
}

// ① NotebookLM에 올릴 소스 묶음: 노트마다 제목·원본 링크·본문
pub fn pack(topic: &str, date: &str, sources: &[Source]) -> String {
    let title = format!("{topic} — NotebookLM 소스");
    let body: String = sources.iter().enumerate().map(|(i, s)| format!("\n\n---\n\n## {}. {}\n> 원본: {} (`{}`)\n\n{}", i + 1, s.name, link(s), s.rel, s.body)).collect();
    format!("{}\n# {title}\n\n> NotebookLM에 이 파일을 소스로 올려 쓰세요. 노트 {}개를 합쳤어요.\n\n## 원본 노트\n{}{body}\n",
        front(&title, date, "notebooklm-source", sources), sources.len(), sources_list(sources))
}

// ②·③ 결과 노트: 머리말 + 제목 + 본문 + 원본 노트 링크
pub fn result(topic: &str, date: &str, label: &str, text: &str, sources: &[Source]) -> String {
    let title = format!("{topic} — {label}");
    format!("{}\n# {title}\n\n{}\n\n## 원본 노트\n{}\n", front(&title, date, "notebooklm-result", sources), fix_cites(text.trim(), sources.len()), sources_list(sources))
}

// AI가 근거를 [[노트 1]]]처럼 위키링크로 쓰면 Obsidian에 없는 노트가 생기므로 [노트 1]로 (번호는 맨 아래 원본 노트 목록)
pub fn fix_cites(text: &str, n: usize) -> String {
    let mut t = text.to_string();
    for i in 1..=n.max(1) {
        let k = format!("노트 {i}");
        for bad in [format!("[[{k}]]]"), format!("[[{k}]]"), format!("[{k}]]"), format!("[[{k}]")] { t = t.replace(&bad, &format!("[{k}]")); }
    }
    t
}

// ③ AI 학습 자료 프롬프트: 노트 본문은 budget 글자 안에서 노트마다 고르게 나눔 (로컬 모델 문맥 길이 때문)
pub fn guide_prompt(topic: &str, sources: &[Source], budget: usize) -> String {
    let each = (budget / sources.len().max(1)).max(500);
    let notes: String = sources.iter().enumerate().map(|(i, s)| {
        let cut: String = s.body.chars().take(each).collect();
        let more = if cut.chars().count() < s.body.chars().count() { "\n…(뒤는 생략)" } else { "" };
        format!("\n\n### 노트 {}: {}\n{cut}{more}", i + 1, s.name)
    }).collect();
    format!("아래 노트 {}개만 근거로 \"{topic}\" 학습 자료를 한국어 마크다운으로 만들어 줘. 노트에 없는 내용은 지어내지 말고, 사실마다 근거 노트 번호를 [노트 N]처럼 붙여.\n\
형식:\n## 요약 (3~5줄)\n## 핵심 개념 (개념: 한 줄 설명)\n## 자세한 정리 (주제별 소제목)\n## 자주 묻는 질문 (Q/A 5개)\n## 확인 퀴즈 (5문제, 답은 맨 아래)\n\n# 노트{notes}",
        sources.len())
}

// 같은 이름이 있으면 _2, _3 … (덮어쓰지 않음). 폴더가 없으면 만듦
pub fn write_unique(dir: &Path, base: &str, text: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("폴더를 만들 수 없어요. 외장 디스크 연결을 확인하세요.\n{} ({e})", dir.display()))?;
    for i in 1..100 {
        let name = if i == 1 { format!("{base}.md") } else { format!("{base}_{i}.md") };
        let path = dir.join(&name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                use std::io::Write;
                f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("같은 이름의 노트가 너무 많아요".into())
}

// 파일명: YYYY-MM-DD_주제_종류
pub fn base_name(date: &str, topic: &str, kind: &str) -> String { format!("{date}_{}_{kind}", file_topic(topic)) }

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> (tempdir::Dir, PathBuf) {
        let d = tempdir::Dir::new();
        let v = d.0.clone();
        std::fs::create_dir_all(v.join("A")).unwrap();
        std::fs::create_dir_all(v.join("PW")).unwrap();
        std::fs::write(v.join("A/도커 기초.md"), "---\ntags: [x]\n---\n# 도커\n본문 \"따옴표\"").unwrap();
        std::fs::write(v.join("A/b.md"), "그냥 본문").unwrap();
        std::fs::write(v.join("PW/s.md"), "password: x").unwrap();
        std::fs::write(v.join("A/c.txt"), "x").unwrap();
        (d, v)
    }
    // 테스트용 임시 폴더 (끝나면 지움)
    mod tempdir {
        pub struct Dir(pub std::path::PathBuf);
        impl Dir {
            pub fn new() -> Self {
                let p = std::env::temp_dir().join(format!("baro-nlm-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
        }
        impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    }

    #[test]
    fn reads_and_guards() {
        let (_d, v) = vault();
        let skip = vec![v.canonicalize().unwrap().join("PW").to_string_lossy().into_owned()];
        assert!(read_sources(&v, &[], &skip).unwrap_err().contains("고른 노트가 없어요"));
        let s = read_sources(&v, &["A/도커 기초.md".into(), v.join("A/b.md").to_string_lossy().into(), "A/b.md".into()], &skip).unwrap();
        assert_eq!(s.len(), 2); // 같은 노트 두 번은 한 번만
        assert_eq!(s[0].name, "도커"); // 첫 # 제목
        assert_eq!(s[1].name, "b"); // 제목 없으면 파일명
        assert_eq!(display_name("---\nname: obsidian-markdown\ntitle: \"Obsidian Markdown\"\n---\n# x"), Some("Obsidian Markdown".into()));
        assert_eq!(display_name("---\nname: 'skill-a'\n---\n본문"), Some("skill-a".into()));
        assert!(s[0].body.starts_with("# 도커"));
        assert!(read_sources(&v, &["PW/s.md".into()], &skip).unwrap_err().contains("비밀번호"));
        assert!(read_sources(&v, &["../x.md".into()], &skip).is_err());
        assert!(read_sources(&v, &["A/c.txt".into()], &skip).unwrap_err().contains(".md"));
        assert!(read_sources(&v, &["A/없음.md".into()], &skip).unwrap_err().contains("없어요"));
    }

    #[test]
    fn names_and_files() {
        assert_eq!(file_topic("도커 / 쿠버네티스: 기초?"), "도커-쿠버네티스-기초");
        assert_eq!(file_topic("  ### "), "노트묶음");
        assert_eq!(base_name("2026-12-11", "도커 기초", "NotebookLM소스"), "2026-12-11_도커-기초_NotebookLM소스");
        let (_d, v) = vault();
        let out = out_dir(&v, "");
        let a = write_unique(&out, "x", "하나").unwrap();
        let b = write_unique(&out, "x", "둘").unwrap();
        assert!(a.ends_with("x.md") && b.ends_with("x_2.md"));
        assert_eq!(std::fs::read_to_string(a).unwrap(), "하나");
        assert_eq!(out_dir(&v, "Exports"), v.join("Exports"));
    }

    #[test]
    fn pack_has_front_and_links() {
        let s = vec![Source { rel: "A/도커 기초.md".into(), name: "도커 기초".into(), body: "본문".into() }];
        let p = pack("도커 \"기초\"", "2026-12-11", &s);
        assert!(p.starts_with("---\ntitle: \"도커 \\\"기초\\\" — NotebookLM 소스\"\ncreated: 2026-12-11\n"));
        assert!(p.contains("source_files:\n  - \"A/도커 기초.md\"\ntags: [notebooklm, baro]"));
        assert!(p.contains("1. [[A/도커 기초|도커 기초]]"));
        assert!(p.contains("## 1. 도커 기초\n> 원본: [[A/도커 기초|도커 기초]]"));
        let r = result("도커", "2026-12-11", "NotebookLM 자료", "  결과  ", &s);
        assert!(r.contains("# 도커 — NotebookLM 자료\n\n결과\n\n## 원본 노트\n1. [[A/도커 기초|도커 기초]]"));
        assert_eq!(fix_cites("가 [[노트 1]]]. 나 [[노트 2]], 다 [노트 1] 라 [[노트 12]]", 2), "가 [노트 1]. 나 [노트 2], 다 [노트 1] 라 [[노트 12]]");
        assert_eq!(strip_front("---\na: 1\n---\n본문"), "본문");
        assert_eq!(strip_front("본문만"), "본문만");
    }

    #[test]
    fn prompt_splits_budget() {
        let s = vec![Source { rel: "a.md".into(), name: "a".into(), body: "가".repeat(3000) }, Source { rel: "b.md".into(), name: "b".into(), body: "나".repeat(10) }];
        let p = guide_prompt("주제", &s, 2000);
        assert!(p.contains(&"가".repeat(1000)) && !p.contains(&"가".repeat(1001)));
        assert!(p.contains("(뒤는 생략)") && p.contains(&"나".repeat(10)));
    }
}
