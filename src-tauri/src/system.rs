// macOS 시스템 연동: 앞 앱 찾기, 창 배치, 시스템 명령, 파일 검색, 붙여넣기
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

// 권한 오류는 "PERM:종류" 형태로 돌려주고 화면에서 안내함
fn osascript(script: &str) -> Result<(), String> {
    let o = Command::new("osascript").args(["-e", script]).output().map_err(|e| e.to_string())?;
    if o.status.success() { return Ok(()); }
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    if err.contains("-1743") { return Err("PERM:automation".into()); }        // 자동화 권한 없음
    if err.contains("-1719") || err.contains("-25211") { return Err("PERM:accessibility".into()); } // 손쉬운 사용 권한 없음
    Err(err.trim().to_string())
}

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" { fn AXIsProcessTrusted() -> bool; }

// 손쉬운 사용 권한이 있는지 (창 관리·붙여넣기에 필요)
pub fn ax_trusted() -> bool {
    #[cfg(target_os = "macos")]
    return unsafe { AXIsProcessTrusted() };
    #[cfg(not(target_os = "macos"))]
    true
}

pub fn need_ax() -> Result<(), String> { if ax_trusted() { Ok(()) } else { Err("PERM:accessibility".into()) } }

// 시스템 설정의 해당 권한 화면 열기
pub fn open_settings(kind: &str) -> Result<(), String> {
    let pane = match kind { "automation" => "Privacy_Automation", "input" => "Privacy_ListenEvent", _ => "Privacy_Accessibility" };
    Command::new("open").arg(format!("x-apple.systempreferences:com.apple.preference.security?{pane}"))
        .spawn().map(|_| ()).map_err(|e| e.to_string())
}

// Baro를 띄우기 직전에 앞에 있던 앱의 pid와 번들 ID
pub fn frontmost() -> (Option<i32>, Option<String>) {
    let Ok(asn) = Command::new("lsappinfo").arg("front").output() else { return (None, None) };
    let asn = String::from_utf8_lossy(&asn.stdout).trim().to_string();
    let field = |key: &str| -> Option<String> {
        let o = Command::new("lsappinfo").args(["info", "-only", key, &asn]).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().rsplit('=').next()?.trim_matches('"').to_string())
    };
    (field("pid").and_then(|p| p.parse().ok()), field("bundleid").filter(|b| !b.is_empty() && b != "[ NULL ]"))
}

// 앱을 앞으로 가져오기 (권한 필요 없음)
pub fn activate(bundle: &str) {
    let _ = Command::new("open").args(["-b", bundle]).spawn();
}

// area: 작업 영역(메뉴 막대·Dock 제외) x, y, w, h (포인트 단위)
pub fn layout(pid: i32, kind: &str, area: (i32, i32, i32, i32)) -> Result<(), String> {
    let (x, y, w, h) = area;
    let rect = match kind {
        "left" => Some((x, y, w / 2, h)),
        "right" => Some((x + w / 2, y, w - w / 2, h)),
        "top" => Some((x, y, w, h / 2)),
        "bottom" => Some((x, y + h / 2, w, h - h / 2)),
        "max" => Some((x, y, w, h)),
        "center" => None,
        _ => return Err(format!("알 수 없는 배치: {kind}")),
    };
    let body = match rect {
        // 일부 앱은 크기 변경 후 위치가 밀려서 위치를 한 번 더 지정
        Some((rx, ry, rw, rh)) => format!(
            "set position of window 1 to {{{rx}, {ry}}}\nset size of window 1 to {{{rw}, {rh}}}\nset position of window 1 to {{{rx}, {ry}}}"),
        None => format!(
            "set {{ww, hh}} to size of window 1\nset position of window 1 to {{{x} + ({w} - ww) div 2, {y} + ({h} - hh) div 2}}"),
    };
    osascript(&format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid})\n{body}\nend tell"))
}

pub fn run(cmd: &str) -> Result<(), String> {
    match cmd {
        "sleep" => Command::new("pmset").arg("sleepnow").spawn().map(|_| ()).map_err(|e| e.to_string()),
        "lock" => Command::new("pmset").arg("displaysleepnow").spawn().map(|_| ()).map_err(|e| e.to_string()),
        "trash" => osascript("tell application \"Finder\" to empty trash"),
        "dark" => osascript("tell application \"System Events\" to tell appearance preferences to set dark mode to not dark mode"),
        "mute" => osascript("set volume output muted (not (output muted of (get volume settings)))"),
        _ => Err(format!("알 수 없는 명령: {cmd}")),
    }
}

// 앞 앱에 ⌘V 보내기 (손쉬운 사용 권한 필요)
pub fn paste() -> Result<(), String> {
    std::thread::sleep(std::time::Duration::from_millis(150));
    osascript("tell application \"System Events\" to keystroke \"v\" using command down")
}

// Spotlight로 홈 폴더 파일 검색. 개발 폴더·숨김 폴더는 제외하고 이름이 검색어로 시작하는 것 우선
pub fn find_files(q: &str, n: usize) -> Vec<String> {
    let Some(home) = dirs::home_dir() else { return vec![] };
    mdfind_name(q, &[home], n)
}

// 파일 찾기 화면: 홈 폴더 + 연결된 외장 디스크(/Volumes/*, 시스템 디스크 바로가기는 제외)
pub fn find_files_wide(q: &str, n: usize) -> Vec<String> {
    let mut roots: Vec<std::path::PathBuf> = dirs::home_dir().into_iter().collect();
    if let Ok(rd) = std::fs::read_dir("/Volumes") {
        roots.extend(rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).map(|e| e.path()));
    }
    mdfind_name(q, &roots, n)
}

// 파일 찾기 화면을 검색어 없이 열 때: 최근 90일에 바뀐 파일을 최근 순으로 (폴더 제외).
// 홈 전체는 느려서(수 초) 사용자 폴더와 외장 디스크만, 각 위치를 동시에 찾음.
// 처음 한 번은 1~7초 걸려서, 앱을 켠 뒤 뒤에서 미리 만들어 두고(warm_recent) 그 뒤로는 묵은 결과를 바로 주면서 뒤에서 새로 고침
type RecentCache = Option<(std::time::Instant, Vec<String>)>;
static RECENT: std::sync::Mutex<RecentCache> = std::sync::Mutex::new(None);
static REFRESHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const RECENT_FRESH_SECS: u64 = 120;

pub fn recent_files(n: usize) -> Vec<String> {
    use std::sync::atomic::Ordering;
    let cached = RECENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    if let Some((at, v)) = cached {
        if at.elapsed().as_secs() >= RECENT_FRESH_SECS && !REFRESHING.swap(true, Ordering::SeqCst) {
            std::thread::spawn(move || { scan_recent(n); REFRESHING.store(false, Ordering::SeqCst); });
        }
        return v;
    }
    scan_recent(n)
}

// 앱을 켠 직후 뒤에서 미리 만들어 둠 (파일 고르기·파일 찾기를 처음 열 때 기다리지 않게)
pub fn warm_recent() {
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(4)); recent_files(4000); });
}

fn scan_recent(n: usize) -> Vec<String> {
    let mut roots: Vec<std::path::PathBuf> = dirs::home_dir().into_iter()
        .flat_map(|h| ["Desktop", "Downloads", "Documents", "Pictures", "Movies", "Music"].map(|d| h.join(d)))
        .filter(|p| p.is_dir()).collect();
    if let Ok(rd) = std::fs::read_dir("/Volumes") {
        roots.extend(rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).map(|e| e.path()));
    }
    let q = "kMDItemFSContentChangeDate >= $time.today(-90) && kMDItemContentType != public.folder";
    let handles: Vec<_> = roots.into_iter().map(|r| std::thread::spawn(move || {
        Command::new("mdfind").arg("-onlyin").arg(&r).arg(q).stderr(Stdio::null()).output()
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(String::from).collect::<Vec<_>>()).unwrap_or_default()
    })).collect();
    let mut seen = std::collections::HashSet::new(); // mdfind가 같은 경로를 두 번 주기도 함
    let mut out: Vec<(std::time::SystemTime, String)> = handles.into_iter().flat_map(|h| h.join().unwrap_or_else(|_| { crate::log::write("실패 최근 파일 검색 스레드 패닉"); vec![] }))
        .filter(|l| seen.insert(l.clone()))
        .filter(|l| !SKIP.iter().any(|s| l.contains(s)) && !l.rsplit('/').next().unwrap_or("").starts_with("._"))
        .filter_map(|l| std::fs::metadata(&l).ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok()).map(|t| (t, l)))
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.0));
    let v: Vec<String> = out.into_iter().take(n).map(|(_, l)| l).collect();
    *RECENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((std::time::Instant::now(), v.clone()));
    v
}

const SKIP: [&str; 6] = ["/node_modules/", "/Library/", "/.", "/target/", ".app/", "/dist/"];

fn mdfind_name(q: &str, roots: &[std::path::PathBuf], n: usize) -> Vec<String> {
    if roots.is_empty() { return vec![] }
    let mut cmd = Command::new("mdfind");
    for r in roots { cmd.arg("-onlyin").arg(r); }
    let Ok(mut child) = cmd.args(["-name", q])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return vec![] };
    let Some(stdout) = child.stdout.take() else { let _ = child.kill(); let _ = child.wait(); return vec![] };
    let mut out: Vec<String> = BufReader::new(stdout).lines()
        .map_while(Result::ok)
        .filter(|l| !SKIP.iter().any(|s| l.contains(s)))
        .take(n.max(200))
        .collect();
    let _ = child.kill();
    let _ = child.wait();
    let ql = q.to_lowercase();
    out.sort_by_key(|p| {
        let name = p.rsplit('/').next().unwrap_or("").to_lowercase();
        (!name.starts_with(&ql), p.len())
    });
    out.truncate(n);
    out
}

// 파일 찾기 화면 오른쪽 미리보기. 글 파일은 앞부분 글자, 그 밖(이미지·PDF·영상·문서)은 Quick Look 썸네일, 폴더는 안의 이름들
#[derive(serde::Serialize, Clone)]
pub struct FilePreview { pub kind: &'static str, pub text: String, pub image: String, pub size: u64, pub modified: u64, pub truncated: bool }

const TEXT_MAX: usize = 64 * 1024;

// 확장자로 읽는 방법 고르기: macOS textutil로 글을 뽑는 문서 / 그 밖
pub fn is_textutil_ext(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    path.contains('.') && matches!(ext.as_str(), "doc" | "docx" | "rtf" | "odt" | "html" | "htm")
}

// 앞 max_lines줄, max_chars글자까지만 (글자 단위로 잘라 한글이 깨지지 않게). 잘렸으면 true
pub fn truncate_text(s: &str, max_lines: usize, max_chars: usize) -> (String, bool) {
    let mut out = String::new();
    let (mut lines, mut chars) = (0, 0);
    for line in s.split_inclusive('\n') {
        if lines >= max_lines { return (out, true); }
        for c in line.chars() {
            if chars >= max_chars { return (out, true); }
            out.push(c);
            chars += 1;
        }
        lines += 1;
    }
    (out, false)
}

// 바깥 프로그램을 시간 제한 안에서 실행: 넘기면 죽이고 None. 표준 출력을 돌려줌 (경로는 인자로 따로 넘겨 셸을 거치지 않음)
fn run_timeout(mut cmd: Command, secs: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || { let mut v = Vec::new(); let _ = out.by_ref().take(8 * 1024 * 1024).read_to_end(&mut v); v });
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        match child.try_wait() {
            Ok(Some(st)) => return if st.success() { reader.join().ok() } else { None },
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(30)),
            _ => { let _ = child.kill(); let _ = child.wait(); return None; }
        }
    }
}

// 같은 파일(경로+수정 시각)은 다시 만들지 않음: 최근 64개
type PreviewCache = std::sync::Mutex<Vec<((String, u64), FilePreview)>>;
fn preview_cache() -> &'static PreviewCache {
    static C: std::sync::OnceLock<PreviewCache> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

pub fn file_preview(path: &str, tmp: &std::path::Path) -> Result<FilePreview, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let key = (path.to_string(), modified);
    {
        let mut c = preview_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = c.iter().position(|(k, _)| *k == key) { let hit = c.remove(i); let p = hit.1.clone(); c.push(hit); return Ok(p); }
    }
    let p = build_preview(path, tmp, &meta, modified)?;
    if p.kind != "none" { // 못 만든 결과는 기억하지 않음 (다시 눌러 보면 될 수도 있으니)
        let mut c = preview_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        c.push((key, p.clone()));
        if c.len() > 64 { c.remove(0); }
    }
    Ok(p)
}

// 목록 줄에 보일 크기와 수정 시각 (초)
#[derive(serde::Serialize)]
pub struct FileStat { pub size: u64, pub modified: u64 }

pub fn file_stats(paths: &[String]) -> Vec<Option<FileStat>> {
    paths.iter().map(|p| std::fs::metadata(p).ok().map(|m| FileStat {
        size: m.len(),
        modified: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0),
    })).collect()
}

fn build_preview(path: &str, tmp: &std::path::Path, meta: &std::fs::Metadata, modified: u64) -> Result<FilePreview, String> {
    use base64::Engine;
    let mut p = FilePreview { kind: "none", text: String::new(), image: String::new(), size: meta.len(), modified, truncated: false };
    if meta.is_dir() {
        let mut names: Vec<String> = std::fs::read_dir(path).map_err(|e| e.to_string())?.flatten()
            .map(|e| { let n = e.file_name().to_string_lossy().to_string(); if e.path().is_dir() { n + "/" } else { n } })
            .filter(|n| !n.starts_with('.')).collect();
        names.sort();
        p.truncated = names.len() > 300;
        names.truncate(300);
        p.kind = "dir";
        p.text = names.join("\n");
        return Ok(p);
    }
    // 워드·RTF·HTML 등: macOS textutil로 글만 뽑기 (실패하면 아래 썸네일로)
    if is_textutil_ext(path) && meta.len() < 50 * 1024 * 1024 {
        let mut c = Command::new("textutil");
        c.args(["-convert", "txt", "-stdout"]).arg(path);
        if let Some(out) = run_timeout(c, 5) {
            let (t, cut) = truncate_text(String::from_utf8_lossy(&out).trim(), 60, 4000);
            if !t.trim().is_empty() { p.kind = "text"; p.text = t; p.truncated = cut; return Ok(p); }
        }
    }
    // 앞 64KB에 NUL이 없고 UTF-8이면 글 파일 (끝에서 잘린 글자는 버림)
    let mut buf = vec![0u8; TEXT_MAX.min(meta.len() as usize)];
    if let Ok(mut f) = std::fs::File::open(path) {
        use std::io::Read;
        let n = f.read(&mut buf).unwrap_or(0);
        buf.truncate(n);
    }
    if !buf.is_empty() && !buf.contains(&0) {
        let s = match std::str::from_utf8(&buf) { Ok(s) => Some(s), Err(e) if e.error_len().is_none() => std::str::from_utf8(&buf[..e.valid_up_to()]).ok(), _ => None };
        if let Some(s) = s {
            p.kind = "text";
            p.text = s.to_string();
            p.truncated = meta.len() as usize > buf.len();
            return Ok(p);
        }
    }
    // Quick Look 썸네일 (파일마다 임시 폴더를 따로 써서 동시에 불려도 섞이지 않게)
    let out = tmp.join(format!("ql-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut c = Command::new("qlmanage");
    c.args(["-t", "-s", "800", "-o"]).arg(&out).arg(path);
    let _ = run_timeout(c, 5);
    let png = std::fs::read_dir(&out).ok().and_then(|rd| rd.flatten().map(|e| e.path()).find(|f| f.extension().is_some_and(|x| x == "png")));
    if let Some(bytes) = png.and_then(|f| std::fs::read(f).ok()) {
        p.kind = "image";
        p.image = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes));
    }
    let _ = std::fs::remove_dir_all(&out);
    Ok(p)
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn textutil_ext_by_extension() {
        assert!(is_textutil_ext("/a/b/보고서.DOCX"));
        assert!(is_textutil_ext("/a/x.rtf"));
        assert!(!is_textutil_ext("/a/x.pdf"));
        assert!(!is_textutil_ext("/a/docx")); // 확장자가 아니라 이름
    }

    #[test]
    fn truncate_by_lines_and_chars() {
        assert_eq!(truncate_text("a\nb\nc\n", 2, 100), ("a\nb\n".to_string(), true));
        assert_eq!(truncate_text("가나다라", 10, 2), ("가나".to_string(), true));
        assert_eq!(truncate_text("짧다", 10, 100), ("짧다".to_string(), false));
    }

    #[test]
    fn stats_of_missing_file_is_none() {
        let v = file_stats(&["/nonexistent/baro-x".to_string()]);
        assert!(v[0].is_none());
    }
}
