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
