// 영어 단어 복습: Vault에 있는 전용 창 앱(단어 복습.app, Swift + WKWebView)을 연다.
// 그 앱이 vocab_app.py 서버를 띄우고 닫을 때 함께 끝냄. 계산·기록은 vocab.py만 (기술 결정 25).
// Baro 안에서 외부 주소 창(WebviewUrl::External)을 직접 만들면 웹 화면이 창에 표시되지 않아 이 방식을 씀.
use std::path::Path;
use std::process::Command;

pub fn open(vault: &Path) -> Result<(), String> {
    let app = vault.join("999_System/Scripts/vocab/단어 복습.app");
    if !app.is_dir() { return Err(format!("단어 복습 앱이 없어요: {}", app.display())); }
    // 이미 켜져 있으면 그 창을 앞으로 가져옴
    let ok = Command::new("open").arg("-a").arg(&app).status().map_err(|e| e.to_string())?.success();
    if ok { Ok(()) } else { Err("단어 복습 앱을 열지 못했어요.".into()) }
}

// ── 바탕화면 홈 '오늘의 단어' 카드: vocab.py --json 결과만 받아 그린다 ──
fn python() -> &'static str {
    ["/opt/homebrew/bin/python3", "/usr/local/bin/python3", "/usr/bin/python3"]
        .into_iter().find(|p| Path::new(p).exists()).unwrap_or("python3")
}

fn run(vault: &Path, args: &[&str]) -> Result<serde_json::Value, String> {
    let script = vault.join("999_System/Scripts/vocab/vocab.py");
    if !script.is_file() { return Err("vocab.py가 없어요.".into()); }
    let out = Command::new(python()).arg(&script).args(args).arg("--json").arg("--vault").arg(vault)
        .output().map_err(|e| format!("Python 실행 실패: {e}"))?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| format!("vocab.py 응답을 읽지 못했어요: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")))?;
    if v["ok"].as_bool() == Some(true) { Ok(v) } else { Err(v["error"].as_str().unwrap_or("vocab.py 오류").to_string()) }
}

/// 오늘 복습할 단어 (읽기 전용: --json due는 세션 노트를 만들지 않음). 카드에 필요한 칸만 넘김
pub fn due(vault: &Path) -> Result<serde_json::Value, String> {
    let v = run(vault, &["due"])?;
    const KEEP: [&str; 9] = ["word", "meaning_ko", "part_of_speech", "phonetic", "example_en", "example_ko", "mnemonic", "overdue_days", "status"];
    let items: Vec<serde_json::Value> = v["items"].as_array().map(|a| a.iter().map(|w| {
        serde_json::Value::Object(KEEP.iter().map(|k| (k.to_string(), w[*k].clone())).collect())
    }).collect()).unwrap_or_default();
    Ok(serde_json::json!({ "count": items.len(), "items": items }))
}

/// 결과 기록: 1 기억남 · 2 애매함 · 3 잊어버림 (간격 계산·백업·로그는 vocab.py)
pub fn grade(vault: &Path, word: &str, result: &str) -> Result<serde_json::Value, String> {
    if !["1", "2", "3"].contains(&result) { return Err("결과는 1/2/3 중 하나".into()); }
    run(vault, &["grade", word, result])
}
