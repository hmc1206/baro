// AI 답변 스트리밍: Ollama(로컬, 기본값) 또는 Claude API (Rust 공식 SDK가 없어 HTTP로 직접 호출)
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::config::Config;

const SYSTEM: &str = "You are a quick assistant inside a desktop launcher. \
Answer concisely in the user's language. Prefer plain text with minimal markdown.";

// Ollama: 모델을 올려 둘 시간, 문맥 길이 (노트 발췌 5개 + 질문이 들어가는 크기. 요청마다 같아야 모델을 다시 올리지 않음)
pub const KEEP_ALIVE: &str = "30m";
pub const NUM_CTX: u32 = 8192;

// 모델은 오늘 날짜를 모르므로 시스템 프롬프트에 넣음
fn system() -> String { format!("{SYSTEM} Today's date: {}.", crate::news::today()) }

#[derive(Serialize, Clone)]
struct Chunk { id: u32, text: String }
#[derive(Serialize, Clone)]
struct Done { id: u32, error: Option<String> }

// fixer가 있으면(뉴스 답변) 고유명사 오타를 기사 표기로 고쳐서 내보냄
pub async fn ask(app: AppHandle, c: Config, id: u32, prompt: String, fixer: Option<crate::news::Fixer>) {
    let mut fixer = fixer.filter(|f| !f.is_empty());
    let send = |text: String| { if !text.is_empty() { let _ = app.emit("ai-chunk", Chunk { id, text }); } };
    let mut on_text = |t: &str| send(match fixer.as_mut() { Some(f) => f.push(t), None => t.to_string() });
    let r = if c.ai_provider == "claude" {
        stream(c.anthropic_api_key.trim(), &c.ai_model, &prompt, &mut on_text).await
    } else {
        ollama(c.ollama_url.trim_end_matches('/'), &c.ollama_model, &prompt, &mut on_text).await
    };
    if let Some(f) = fixer.as_mut() { send(f.finish()); }
    let _ = app.emit("ai-done", Done { id, error: r.err() });
}

fn ollama_body(model: &str, prompt: &str) -> Value {
    json!({
        "model": model,
        "stream": true,
        "think": false, // 생각 과정은 건너뛰고 바로 답변 (런처에선 빠른 응답이 중요)
        "keep_alive": KEEP_ALIVE, // 답변 뒤에도 모델을 메모리에 둠 (다음 질문에서 다시 올리는 시간 절약)
        "options": { "num_ctx": NUM_CTX },
        "messages": [{ "role": "system", "content": system() }, { "role": "user", "content": prompt }],
    })
}

// 모델을 미리 메모리에 올림 (질문 전에 불러 두면 첫 글자가 빨라짐). 실패해도 조용히 무시
pub async fn warm_chat(url: &str, model: &str) {
    let body = json!({ "model": model, "keep_alive": KEEP_ALIVE, "options": { "num_ctx": NUM_CTX }, "messages": [] });
    crate::log::warn("AI 모델 미리 올리기", reqwest::Client::new().post(format!("{url}/api/chat")).timeout(std::time::Duration::from_secs(120)).json(&body).send().await);
}

// Ollama /api/chat: 한 줄에 JSON 하나씩(NDJSON) 스트리밍
async fn ollama(url: &str, model: &str, prompt: &str, mut on_text: impl FnMut(&str)) -> Result<(), String> {
    let body = ollama_body(model, prompt);
    let res = reqwest::Client::new().post(format!("{url}/api/chat")).json(&body).send().await
        .map_err(|_| "Ollama에 연결하지 못했어요. Ollama 앱이 켜져 있는지 확인하세요.".to_string())?;
    if res.status().as_u16() == 404 {
        return Err(format!("{model} 모델이 없어요. 터미널에서 `ollama pull {model}`로 받거나 설정의 ollama_model을 바꾸세요."));
    }
    if !res.status().is_success() {
        let s = res.status();
        return Err(format!("Ollama 오류 {s}: {}", res.text().await.unwrap_or_default()));
    }
    let mut buf: Vec<u8> = Vec::new();
    let mut body = res.bytes_stream();
    while let Some(chunk) = body.next().await {
        buf.extend_from_slice(&chunk.map_err(|e| format!("Ollama 연결 오류: {e}"))?);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
            if let Some(e) = v["error"].as_str() { return Err(format!("Ollama 오류: {e}")); }
            if let Some(text) = v["message"]["content"].as_str() {
                if !text.is_empty() { on_text(text); }
            }
        }
    }
    Ok(())
}

async fn stream(key: &str, model: &str, prompt: &str, mut on_text: impl FnMut(&str)) -> Result<(), String> {
    let body = json!({
        "model": model,
        "max_tokens": 64000,
        "stream": true,
        // 런처의 짧은 질의응답이라 effort는 low
        "output_config": { "effort": "low" },
        // 안전 분류기가 거절하면 서버가 다른 모델로 자동 재시도
        "fallbacks": "default",
        "system": system(),
        "messages": [{ "role": "user", "content": prompt }],
    });
    let res = reqwest::Client::new()
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", key)
        .header("anthropic-version", "2026-10-21")
        .header("anthropic-beta", "server-side-fallback-2026-07-01")
        .json(&body)
        .send().await
        .map_err(|e| format!("네트워크 오류: {e}"))?;

    let status = res.status();
    if !status.is_success() {
        let text = res.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<Value>(&text).ok()
            .and_then(|v| v["error"]["message"].as_str().map(String::from))
            .unwrap_or(text);
        return Err(match status.as_u16() {
            401 => "API 키가 올바르지 않아요. 설정 파일의 anthropic_api_key를 확인하세요.".into(),
            429 => "요청 한도를 넘었어요. 잠시 후 다시 시도하세요.".into(),
            _ => format!("API 오류 {status}: {msg}"),
        });
    }

    // SSE: 이벤트는 빈 줄로 구분. 한글이 청크 경계에서 잘리지 않도록 바이트 단위로 모아서 자름
    let mut buf: Vec<u8> = Vec::new();
    let mut body = res.bytes_stream();
    while let Some(chunk) = body.next().await {
        buf.extend_from_slice(&chunk.map_err(|e| format!("네트워크 오류: {e}"))?);
        while let Some(pos) = buf.windows(2).position(|w| w == b"\n\n") {
            let ev: Vec<u8> = buf.drain(..pos + 2).collect();
            for line in String::from_utf8_lossy(&ev).lines() {
                let Some(data) = line.strip_prefix("data: ") else { continue };
                let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
                match v["type"].as_str() {
                    Some("content_block_delta") if v["delta"]["type"] == "text_delta" => {
                        on_text(v["delta"]["text"].as_str().unwrap_or(""));
                    }
                    Some("message_delta") if v["delta"]["stop_reason"] == "refusal" => {
                        return Err("이 요청에는 답할 수 없어요.".into());
                    }
                    Some("error") => {
                        return Err(format!("API 오류: {}", v["error"]["message"].as_str().unwrap_or("알 수 없음")));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    // 로컬 Ollama가 켜져 있어야 함: cargo test --release ollama -- --ignored
    #[test]
    #[ignore]
    fn ollama_streams_answer() {
        let mut out = String::new();
        tauri::async_runtime::block_on(super::ollama("http://localhost:11434", "qwen3.5:9b", "1+1은? 숫자만", |t| out.push_str(t))).unwrap();
        assert!(out.contains('2'), "{out}");
        let e = tauri::async_runtime::block_on(super::ollama("http://localhost:11434", "nope:1b", "hi", |_| {})).unwrap_err();
        assert!(e.contains("ollama pull"), "{e}");
    }

    use super::*;
    // 노트에게 묻기 구간별 시간: BARO_EMBED=<뜻 색인 복사본> [BARO_OLD=1: keep_alive·num_ctx 없이] [BARO_UNLOAD=1: 시작 전 모델 내림]
    // cargo test --release ask_timing -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ask_timing() {
        use std::time::Instant;
        let url = "http://localhost:11434";
        let old = std::env::var("BARO_OLD").is_ok();
        if let Ok(f) = std::env::var("BARO_EMBED") { crate::embed::init(std::path::Path::new(&f)); }
        if let Ok(f) = std::env::var("BARO_NOTES") { crate::vault::init(std::path::Path::new(&f)); } // 앱처럼 노트 캐시를 먼저 읽음 (복사본)
        let client = reqwest::Client::new();
        let unload = |m: &str| { let _ = tauri::async_runtime::block_on(client.post(format!("{url}/api/generate")).json(&json!({"model": m, "keep_alive": 0})).send()); };
        if std::env::var("BARO_UNLOAD").is_ok() { unload("qwen3.5:9b"); unload(crate::embed::MODEL); std::thread::sleep(std::time::Duration::from_secs(2)); }
        let qs = ["scp와 rsync 차이가 뭐였지", "정해진 시간마다 작업을 자동으로 돌리기", "Mac-AI 프로젝트 남은 작업"];
        for q in qs {
            let t0 = Instant::now();
            let ix = crate::rag::index(std::path::Path::new("/Volumes/Disk/MyBrain"), &[]);
            let t_ix = t0.elapsed();
            let t = Instant::now();
            let qv = tauri::async_runtime::block_on(crate::embed::embed(url, &[q.to_string()])).ok().and_then(|mut v| v.pop());
            let t_emb = t.elapsed();
            let t = Instant::now();
            let hits = crate::rag::rank(&ix, q, qv.as_deref(), 5);
            let t_rank = t.elapsed();
            let prompt = crate::rag::prompt(q, &hits);
            let mut body = super::ollama_body("qwen3.5:9b", &prompt);
            if old { let o = body.as_object_mut().unwrap(); o.remove("keep_alive"); o.remove("options"); }
            let t = Instant::now();
            let (mut first, mut stats, mut n_chunks) = (None, Value::Null, 0);
            tauri::async_runtime::block_on(async {
                let res = client.post(format!("{url}/api/chat")).json(&body).send().await.unwrap();
                let mut st = res.bytes_stream();
                let mut buf: Vec<u8> = vec![];
                while let Some(c) = st.next().await {
                    buf.extend_from_slice(&c.unwrap());
                    while let Some(p) = buf.iter().position(|b| *b == b'\n') {
                        let line: Vec<u8> = buf.drain(..=p).collect();
                        let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                        if v["done"] == true { stats = v; }
                        else if v["message"]["content"].as_str().is_some_and(|s| !s.is_empty()) { n_chunks += 1; if first.is_none() { first = Some(t.elapsed()); } }
                    }
                }
            });
            let ms = |k: &str| stats[k].as_f64().unwrap_or(0.0) / 1e6;
            println!("Q: {q}\n  색인 {:?} | 질문 임베딩 {:?} | 순위 {:?} | 프롬프트 {}자",
                t_ix, t_emb, t_rank, prompt.chars().count());
            println!("  첫 글자 {:.1}s | 전체 {:.1}s | 모델 올리기 {:.0}ms | 프롬프트 처리 {}토큰 {:.0}ms | 생성 {}토큰 {:.0}ms | 청크 {n_chunks}",
                first.map(|f| f.as_secs_f32()).unwrap_or(-1.0), t.elapsed().as_secs_f32(), ms("load_duration"),
                stats["prompt_eval_count"], ms("prompt_eval_duration"), stats["eval_count"], ms("eval_duration"));
        }
    }
}
