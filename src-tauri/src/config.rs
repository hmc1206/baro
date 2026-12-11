// 사용자 설정 파일 (~/Library/Application Support/dev.hmc.baro/config.json)
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use crate::secret::Store;

#[derive(Serialize, Deserialize, Clone)]
pub struct Quicklink { pub keyword: String, pub name: String, pub url: String }

#[derive(Serialize, Deserialize, Clone)]
pub struct Snippet { pub keyword: String, pub name: String, pub text: String }

// 사용자가 만드는 노트 검색: Obsidian 폴더 하나를 정해진 방식으로 검색
// kind: "commands"(명령어 사전) | "notes"(일반 노트) | "snippets"(스니펫 모음) | "passwords"(비밀번호 모음: 머리말 password) | "curriculum"(커리큘럼: 머리말 status·week + 체크박스 진도)
#[derive(Serialize, Deserialize, Clone)]
pub struct NoteSearch { pub id: String, pub name: String, pub dir: String, pub kind: String }

pub const NOTE_KINDS: &[&str] = &["commands", "notes", "snippets", "passwords", "curriculum", "write"];

// 노션 계정: 내부 통합 토큰(notion.so/my-integrations)과 캘린더 색. databases가 비면 통합에 연결된 날짜 DB 전부
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct NotionAccount { pub name: String, pub token: String, pub color: String, pub databases: Vec<String> }

// TimeTree 계정 (읽기 전용): 이메일·비밀번호로 로그인해 일정을 하루 한 번 받아옴. calendars가 비면 모든 캘린더 (이름 또는 id)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct TimetreeAccount { pub name: String, pub email: String, pub password: String, pub color: String, pub calendars: Vec<String> }

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    // "ollama"(내 Mac에서 무료 실행) 또는 "claude"(API 키 필요)
    pub ai_provider: String,
    pub ollama_url: String,
    pub ollama_model: String,
    pub anthropic_api_key: String,
    pub ai_model: String,
    pub quicklinks: Vec<Quicklink>,
    pub snippets: Vec<Snippet>,
    // 확장 스토어 목록(index.json) 주소. https:// 또는 file://
    pub store_url: String,
    // 노트 검색 목록 (Baro의 "노트 검색 관리"에서 추가·수정)
    pub note_searches: Vec<NoteSearch>,
    // 기능별 전역 단축키 (예: "Alt+Space"). 노트 검색은 "note:<id>". 빈 값이면 사용 안 함
    pub hotkeys: BTreeMap<String, String>,
    // AI 답변을 Obsidian 노트로 저장할 폴더 (AI 화면에서 ⌘S)
    pub ai_save_dir: String,
    // NotebookLM 자료 저장 폴더 (비면 Vault/00_Inbox/NotebookLM, 상대 경로는 Vault 기준)
    pub notebooklm_dir: String,
    // 전체 노트 그래프로 볼 Obsidian Vault 폴더
    pub vault_dir: String,
    // 클립보드 기록 (복사한 글 최근 200개, 비밀번호·키처럼 보이는 글은 제외)
    pub clipboard_history: bool,
    // 스니펫 자동 확장: 어느 앱에서든 ";키워드" 입력 → 본문 (입력 모니터링 권한 필요, 기본 꺼짐)
    pub snippet_expand: bool,
    // 캘린더·할 일: 노션 계정 여러 개의 일정 DB를 합쳐 보기
    pub notion_accounts: Vec<NotionAccount>,
    // 캘린더: TimeTree 일정도 함께 보기 (읽기 전용)
    pub timetree_accounts: Vec<TimetreeAccount>,
    // 아침 할 일 알림: 미리 알림 앱의 "Baro" 목록에 날짜별 요약을 미리 넣어 아이폰이 아침에 알려 줌. 시각은 "HH:MM"
    pub morning_reminder: bool,
    pub morning_time: String,
}

// 고정 기능의 단축키 기본값
pub const HOTKEY_ACTIONS: &[(&str, &str)] = &[("baro", "Alt+Space"), ("ai", ""), ("store", ""), ("graph", ""), ("files", ""), ("memo", ""), ("clipboard", ""), ("calendar", ""), ("vocab", "")];

fn ql(k: &str, n: &str, u: &str) -> Quicklink { Quicklink { keyword: k.into(), name: n.into(), url: u.into() } }
fn sn(k: &str, n: &str, t: &str) -> Snippet { Snippet { keyword: k.into(), name: n.into(), text: t.into() } }

impl Default for Config {
    fn default() -> Self {
        Config {
            ai_provider: "ollama".into(),
            ollama_url: "http://localhost:11434".into(),
            ollama_model: "qwen3.5:9b".into(),
            anthropic_api_key: String::new(),
            ai_model: "claude-opus-5-5".into(),
            quicklinks: vec![
                ql("yt", "YouTube 검색", "https://www.youtube.com/results?search_query={query}"),
                ql("nv", "네이버 검색", "https://search.naver.com/search.naver?query={query}"),
                ql("gh", "GitHub 검색", "https://github.com/search?q={query}"),
                ql("map", "네이버 지도 검색", "https://map.naver.com/p/search/{query}"),
            ],
            snippets: vec![
                sn("today", "오늘 날짜", "{date}"),
                sn("thx", "감사 인사", "확인 감사합니다. 좋은 하루 보내세요!"),
            ],
            store_url: String::new(),
            note_searches: vec![NoteSearch {
                id: "linux".into(), name: "리눅스 명령어 검색".into(), kind: "commands".into(),
                dir: "/Volumes/Disk/MyBrain/02_Knowledge/Linux/01_명령어".into(),
            }],
            hotkeys: [("note:linux", "Alt+L")].iter().map(|(a, k)| (a.to_string(), k.to_string())).collect(),
            ai_save_dir: "/Volumes/Disk/MyBrain/00_Inbox/AI".into(),
            notebooklm_dir: String::new(),
            vault_dir: "/Volumes/Disk/MyBrain".into(),
            clipboard_history: true,
            snippet_expand: false,
            notion_accounts: vec![],
            timetree_accounts: vec![],
            morning_reminder: true,
            morning_time: "08:00".into(),
        }
    }
}

// 같은 키를 쓰는 계정이 둘 이상인지 (키체인 항목 하나를 서로 덮어쓰게 됨)
fn dup_keys(keys: impl Iterator<Item = String>) -> std::collections::HashSet<String> {
    let mut seen = std::collections::HashSet::new();
    keys.filter(|k| !seen.insert(k.clone())).collect()
}

// 설정이 가리키는 키체인 account 전체 (중복 포함). 이메일·이름이 비면 키를 만들 수 없어 제외
fn referenced_keys(c: &Config) -> Vec<String> {
    let mut v = vec!["anthropic".to_string()];
    v.extend(c.timetree_accounts.iter().filter(|a| !a.email.trim().is_empty()).map(|a| format!("timetree:{}", a.email.trim())));
    v.extend(c.notion_accounts.iter().filter(|a| !a.name.trim().is_empty()).map(|a| format!("notion:{}", a.name.trim())));
    v
}

// 키체인으로 옮기는 비밀 목록: (키체인 account, 값). 키가 겹치는 계정은 옮기지 않고 파일에 그대로 둠 (경고만 남김)
fn secrets_mut(c: &mut Config) -> Vec<(String, &mut String)> {
    let dups = dup_keys(referenced_keys(c).into_iter());
    for k in &dups { crate::log::write(&format!("경고 같은 키의 계정이 여러 개라 키체인에 옮기지 않아요({})", kind_of(k))); }
    let mut v = vec![("anthropic".to_string(), &mut c.anthropic_api_key)];
    for a in c.timetree_accounts.iter_mut().filter(|a| !a.email.trim().is_empty()) { v.push((format!("timetree:{}", a.email.trim()), &mut a.password)); }
    for a in c.notion_accounts.iter_mut().filter(|a| !a.name.trim().is_empty()) { v.push((format!("notion:{}", a.name.trim()), &mut a.token)); }
    v.retain(|(k, _)| !dups.contains(k));
    v
}

// 키체인에 Baro가 보관한 적 있는 account 목록 (비밀 아님). 설정에서 사라진 항목을 지우는 데 씀
fn index_path(cfg: &Path) -> std::path::PathBuf { cfg.with_file_name("keychain-index.json") }

// 설정에서 더는 가리키지 않는 키체인 항목을 지움. 지우기 실패한 키는 목록에 남겨 다음에 다시 시도
// 중복으로 옮기지 않은 키도 '가리키는 키'에 들어 있어 지우지 않음
fn cleanup_stale(cfg_path: &Path, c: &Config, s: &dyn Store) {
    let ip = index_path(cfg_path);
    let old: Vec<String> = std::fs::read(&ip).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let cur: std::collections::BTreeSet<String> = referenced_keys(c).into_iter().collect();
    let mut next = cur.clone();
    for k in old.iter().filter(|k| !cur.contains(*k)) {
        match s.delete(k) {
            Ok(()) => crate::log::write(&format!("안 쓰는 키체인 항목을 지웠어요({})", kind_of(k))),
            Err(e) => { crate::log::write(&format!("실패 키체인 항목 지우기({}): {e}", kind_of(k))); next.insert(k.clone()); }
        }
    }
    let next: Vec<String> = next.into_iter().collect();
    if next == old { return; }
    if let Some(b) = crate::log::warn("키체인 목록 직렬화", serde_json::to_vec(&next)) { crate::log::warn("키체인 목록 저장", write_atomic(&ip, &b)); }
}

// 로그에는 비밀 종류만 남김 (이메일·값은 남기지 않음)
fn kind_of(key: &str) -> &str { key.split(':').next().unwrap_or(key) }

// 파일에 쓸 사본: 키체인에 저장하고 다시 읽어 같음을 확인한 비밀은 비움. 하나라도 실패하면 그 값은 그대로 둠 (비밀을 잃지 않음)
fn externalize(c: &Config, s: &dyn Store) -> Config {
    let mut out = c.clone();
    for (key, val) in secrets_mut(&mut out) {
        if val.is_empty() { continue; }
        let same = |r: Result<Option<String>, String>| matches!(r, Ok(Some(ref v)) if v == val.as_str());
        let ok = same(s.get(&key)) || match s.set(&key, val) {
            Ok(()) => same(s.get(&key)),
            Err(e) => { crate::log::write(&format!("실패 키체인 보관({}): {e}", kind_of(&key))); false }
        };
        if ok { val.clear(); } else { crate::log::write(&format!("키체인 확인 실패({}): 설정 파일에 그대로 둠", kind_of(&key))); }
    }
    out
}

// 설정이 비어 있는 비밀은 키체인에서 채움 (메모리 설정만 채우고 파일은 건드리지 않음)
fn resolve(c: &mut Config, s: &dyn Store) {
    for (key, val) in secrets_mut(c) {
        if !val.is_empty() { continue; }
        match s.get(&key) { Ok(Some(v)) => *val = v, Ok(None) => {}, Err(e) => crate::log::write(&format!("실패 키체인 읽기({}): {e}", kind_of(&key))) }
    }
}

// 임시 파일에 쓰고 이름을 바꿈 → 도중에 꺼져도 설정 파일이 반쯤 쓰이지 않음
fn write_atomic(path: &Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let tmp = path.with_extension("json.tmp");
    // 비밀이 들어갈 수 있어 본인만 읽고 쓰게 (0600). 임시 파일이 이미 있어도 모드를 다시 맞춤
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    f.write_all(b)?;
    drop(f);
    std::fs::rename(&tmp, path).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })
}

// 옮긴 비밀만 파일에서 비움. 다른 항목(모르는 항목 포함)은 그대로 둠 (키 순서만 가나다순으로 정렬될 수 있음)
fn blank_in_file(raw: &[u8], before: &Config, after: &Config) -> Result<Vec<u8>, String> {
    let mut v: serde_json::Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if before.anthropic_api_key != after.anthropic_api_key { v["anthropic_api_key"] = "".into(); }
    for (i, (b, a)) in before.timetree_accounts.iter().zip(&after.timetree_accounts).enumerate() {
        if b.password != a.password { v["timetree_accounts"][i]["password"] = "".into(); }
    }
    for (i, (b, a)) in before.notion_accounts.iter().zip(&after.notion_accounts).enumerate() {
        if b.token != a.token { v["notion_accounts"][i]["token"] = "".into(); }
    }
    serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())
}

fn parse(path: &Path) -> Result<Option<(Vec<u8>, Config)>, String> {
    match std::fs::read(path) {
        Ok(b) => { let c = serde_json::from_slice(&b).map_err(|e| format!("설정 파일 형식 오류: {e}"))?; Ok(Some((b, c))) }
        Err(_) => Ok(None),
    }
}

fn create_default(path: &Path) -> Config {
    let c = Config::default();
    if let Some(dir) = path.parent() { crate::log::warn("설정 폴더 만들기", std::fs::create_dir_all(dir)); }
    if let Some(b) = crate::log::warn("기본 설정 직렬화", serde_json::to_vec_pretty(&c)) { crate::log::warn("기본 설정 파일 만들기", write_atomic(path, &b)); }
    c
}

// 키체인 없이 파일 내용 그대로 읽음 (평가 테스트, 비밀이 필요 없는 설정 읽기)
pub fn load_plain(path: &Path) -> Result<Config, String> { Ok(parse(path)?.map(|(_, c)| c).unwrap_or_default()) }

// 파일이 없으면 기본값으로 만들고, 형식이 잘못됐으면 덮어쓰지 않고 오류를 돌려줌
// 파일에 평문 비밀이 있으면 키체인으로 옮기고 파일에서는 비움. 파일에서 빈 비밀은 키체인에서 채워 돌려줌
pub fn load(path: &Path) -> Result<Config, String> { load_with(path, &crate::secret::Keychain) }

pub fn load_with(path: &Path, s: &dyn Store) -> Result<Config, String> {
    let Some((raw, mut c)) = parse(path)? else { return Ok(create_default(path)); };
    let moved = externalize(&c, s);
    if secrets_changed(&c, &moved) {
        match blank_in_file(&raw, &c, &moved).and_then(|b| write_atomic(path, &b).map_err(|e| e.to_string())) {
            Ok(()) => crate::log::write("비밀을 키체인으로 옮기고 설정 파일에서 지웠어요"),
            Err(e) => crate::log::write(&format!("실패 설정 파일에서 비밀 지우기: {e}")),
        }
    }
    resolve(&mut c, s);
    cleanup_stale(path, &c, s);
    Ok(c)
}

fn secrets_changed(a: &Config, b: &Config) -> bool {
    a.anthropic_api_key != b.anthropic_api_key
        || a.timetree_accounts.iter().zip(&b.timetree_accounts).any(|(x, y)| x.password != y.password)
        || a.notion_accounts.iter().zip(&b.notion_accounts).any(|(x, y)| x.token != y.token)
}

pub fn save(path: &Path, c: &Config) -> Result<(), String> { save_with(path, c, &crate::secret::Keychain) }

// 비밀은 키체인에 확인된 것만 파일에서 뺌 → 파일에는 비밀을 새로 쓰지 않음
pub fn save_with(path: &Path, c: &Config, s: &dyn Store) -> Result<(), String> {
    // 직렬화에 실패해도 빈 파일로 덮어쓰지 않음
    let b = serde_json::to_vec_pretty(&externalize(c, s)).map_err(|e| format!("설정을 저장하지 못했어요: {e}"))?;
    write_atomic(path, &b).map_err(|e| e.to_string())?;
    cleanup_stale(path, c, s);
    Ok(())
}

// 지금 있는 기능(고정 기능 + 노트 검색 + 검색어 없는 퀵링크)의 단축키. 저장된 값이 없으면 기본값
pub fn hotkeys(c: &Config) -> BTreeMap<String, String> {
    let fixed = HOTKEY_ACTIONS.iter().map(|(a, k)| (a.to_string(), k.to_string()));
    let notes = c.note_searches.iter().map(|n| (format!("note:{}", n.id), String::new()));
    let links = c.quicklinks.iter().filter(|l| !l.url.contains("{query}")).map(|l| (format!("link:{}", l.keyword), String::new()));
    fixed.chain(notes).chain(links)
        .map(|(a, k)| {
            let v = c.hotkeys.get(&a).cloned()
                .or_else(|| (a == "note:linux").then(|| c.hotkeys.get("linux_wiki").cloned().unwrap_or_else(|| "Alt+L".into())));
            (a, v.unwrap_or(k))
        })
        .collect()
}

// 화면에 넘기는 설정 (API 키는 제외)
#[derive(Serialize)]
pub struct PublicConfig {
    pub ai_ready: bool,
    pub ai_model: String,
    pub quicklinks: Vec<Quicklink>,
    pub snippets: Vec<Snippet>,
    pub store_ready: bool,
    pub note_searches: Vec<NoteSearch>,
    pub notion_accounts: usize, // 토큰을 넣은 노션 계정 수 (토큰은 화면에 넘기지 않음)
    pub timetree_accounts: usize, // 이메일·비밀번호를 넣은 TimeTree 계정 수
    pub error: Option<String>,
}

pub fn public(path: &Path) -> PublicConfig { public_with(path, &crate::secret::Keychain) }

pub fn public_with(path: &Path, s: &dyn Store) -> PublicConfig {
    match load_with(path, s) {
        Ok(c) => PublicConfig {
            ai_ready: c.ai_provider != "claude" || !c.anthropic_api_key.trim().is_empty(),
            ai_model: if c.ai_provider == "claude" { c.ai_model } else { c.ollama_model },
            store_ready: !c.store_url.trim().is_empty(), quicklinks: c.quicklinks, snippets: c.snippets,
            notion_accounts: c.notion_accounts.iter().filter(|a| !a.token.trim().is_empty()).count(),
            timetree_accounts: c.timetree_accounts.iter().filter(|a| !a.email.trim().is_empty() && !a.password.is_empty()).count(),
            note_searches: c.note_searches, error: None },
        Err(e) => PublicConfig { ai_ready: false, ai_model: String::new(), quicklinks: vec![], snippets: vec![], store_ready: false,
            note_searches: vec![], notion_accounts: 0, timetree_accounts: 0, error: Some(e) },
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::secret::Fake;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("baro-cfg-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("config.json")
    }
    fn with_secrets() -> Config {
        let mut c = Config { anthropic_api_key: "sk-A".into(), ..Default::default() };
        c.timetree_accounts = vec![TimetreeAccount { name: "t".into(), email: "a@b.c".into(), password: "pw1".into(), ..Default::default() }];
        c.notion_accounts = vec![NotionAccount { name: "work".into(), token: "tok1".into(), ..Default::default() }];
        c
    }

    #[test]
    fn migrates_plain_secrets_to_store_and_blanks_file() {
        let p = tmp("mig");
        let mut raw: serde_json::Value = serde_json::to_value(with_secrets()).unwrap();
        raw["custom_unknown"] = 7.into();
        std::fs::write(&p, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        let s = Fake::default();
        let c = load_with(&p, &s).unwrap();
        // 메모리 설정은 그대로 채워짐
        assert_eq!((c.anthropic_api_key.as_str(), c.timetree_accounts[0].password.as_str(), c.notion_accounts[0].token.as_str()), ("sk-A", "pw1", "tok1"));
        {
            let m = s.map.lock().unwrap();
            assert_eq!(m.get("anthropic").map(String::as_str), Some("sk-A"));
            assert_eq!(m.get("timetree:a@b.c").map(String::as_str), Some("pw1"));
            assert_eq!(m.get("notion:work").map(String::as_str), Some("tok1"));
        }
        let file = std::fs::read_to_string(&p).unwrap();
        assert!(!file.contains("sk-A") && !file.contains("pw1") && !file.contains("tok1"));
        assert!(file.contains("custom_unknown") && file.contains("a@b.c") && file.contains("\"work\""));
        assert!(!p.with_extension("json.tmp").exists());
        // 다시 읽어도 키체인에서 채워짐
        let c2 = load_with(&p, &s).unwrap();
        assert_eq!((c2.anthropic_api_key.as_str(), c2.notion_accounts[0].token.as_str()), ("sk-A", "tok1"));
    }

    #[test]
    fn keeps_plain_secret_when_store_fails() {
        let p = tmp("fail");
        std::fs::write(&p, serde_json::to_vec_pretty(&with_secrets()).unwrap()).unwrap();
        let s = Fake::default();
        s.fail.store(true, std::sync::atomic::Ordering::Relaxed);
        let c = load_with(&p, &s).unwrap();
        assert_eq!(c.anthropic_api_key, "sk-A");
        let file = std::fs::read_to_string(&p).unwrap();
        assert!(file.contains("sk-A") && file.contains("pw1") && file.contains("tok1"));
        save_with(&p, &c, &s).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("tok1"));
    }

    #[test]
    fn save_never_writes_secrets_to_file() {
        let p = tmp("save");
        let s = Fake::default();
        let c = with_secrets();
        save_with(&p, &c, &s).unwrap();
        let file = std::fs::read_to_string(&p).unwrap();
        assert!(!file.contains("sk-A") && !file.contains("pw1") && !file.contains("tok1"));
        let back = load_with(&p, &s).unwrap();
        assert_eq!((back.anthropic_api_key.as_str(), back.timetree_accounts[0].password.as_str()), ("sk-A", "pw1"));
        // 키체인에만 있는 비밀도 개수에 잡힘
        let pc = public_with(&p, &s);
        assert_eq!((pc.notion_accounts, pc.timetree_accounts), (1, 1));
    }

    #[test]
    fn written_file_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let p = tmp("mode");
        // 임시 파일이 0644로 남아 있어도 결과는 0600
        std::fs::write(p.with_extension("json.tmp"), b"x").unwrap();
        std::fs::set_permissions(p.with_extension("json.tmp"), std::fs::Permissions::from_mode(0o644)).unwrap();
        write_atomic(&p, b"{}").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        save_with(&p, &with_secrets(), &Fake::default()).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn removes_stale_items_but_keeps_referenced() {
        let p = tmp("stale");
        let s = Fake::default();
        let mut c = with_secrets();
        c.notion_accounts.push(NotionAccount { name: "old".into(), token: "tok2".into(), ..Default::default() });
        save_with(&p, &c, &s).unwrap();
        assert!(s.map.lock().unwrap().contains_key("notion:old"));
        // 계정 삭제 + 이메일 변경 → 옛 항목 정리, 남은 계정 항목은 유지
        c.notion_accounts.truncate(1);
        c.timetree_accounts[0].email = "new@b.c".into();
        save_with(&p, &c, &s).unwrap();
        {
            let m = s.map.lock().unwrap();
            assert!(!m.contains_key("notion:old") && !m.contains_key("timetree:a@b.c"));
            assert!(m.contains_key("notion:work") && m.contains_key("timetree:new@b.c") && m.contains_key("anthropic"));
        }
        // 지우기 실패하면 목록에 남겨 다음에 재시도
        c.notion_accounts.clear();
        s.fail.store(true, std::sync::atomic::Ordering::Relaxed);
        save_with(&p, &c, &s).unwrap();
        assert!(s.map.lock().unwrap().contains_key("notion:work"));
        s.fail.store(false, std::sync::atomic::Ordering::Relaxed);
        load_with(&p, &s).unwrap();
        assert!(!s.map.lock().unwrap().contains_key("notion:work"));
    }

    #[test]
    fn duplicate_notion_names_stay_plain_and_are_not_deleted() {
        let p = tmp("dup");
        let s = Fake::default();
        let mut c = with_secrets();
        c.notion_accounts.push(NotionAccount { name: "work".into(), token: "tok2".into(), ..Default::default() });
        c.notion_accounts.push(NotionAccount { name: "solo".into(), token: "tok3".into(), ..Default::default() });
        save_with(&p, &c, &s).unwrap();
        let file = std::fs::read_to_string(&p).unwrap();
        assert!(file.contains("tok1") && file.contains("tok2") && !file.contains("tok3"));
        assert!(!s.map.lock().unwrap().contains_key("notion:work"));
        assert_eq!(s.map.lock().unwrap().get("notion:solo").map(String::as_str), Some("tok3"));
        // 다시 읽어도 두 토큰이 섞이지 않음
        let back = load_with(&p, &s).unwrap();
        assert_eq!((back.notion_accounts[0].token.as_str(), back.notion_accounts[1].token.as_str()), ("tok1", "tok2"));
    }

    use tauri_plugin_global_shortcut::Shortcut;

    // 기본 단축키와 화면에서 만드는 형식(e.code 기반)이 모두 해석되는지
    #[test]
    fn hotkey_strings_parse() {
        for s in ["Alt+Space", "Alt+L", "Alt+KeyL", "Super+Shift+Space", "Control+Alt+Digit1", "Alt+Shift+F5"] {
            assert!(s.parse::<Shortcut>().is_ok(), "{s}");
        }
        assert_eq!("Alt+L".parse::<Shortcut>().unwrap(), "Alt+KeyL".parse::<Shortcut>().unwrap());
    }

    // 검색어 없는 퀵링크만 단축키 대상
    #[test]
    fn quicklinks_without_query_get_hotkeys() {
        let mut c = super::Config::default();
        c.quicklinks.push(super::ql("idea", "아이디어 캔버스 열기", "obsidian://open?path=x"));
        let keys = super::hotkeys(&c);
        assert!(keys.contains_key("link:idea"));
        assert!(!keys.contains_key("link:yt"));
    }
}
