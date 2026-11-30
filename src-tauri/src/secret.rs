// 계정 비밀(TimeTree 비밀번호·노션 토큰·Anthropic API 키)을 macOS 키체인에 보관
// 항목: 종류 "generic password", service "dev.hmc.baro", account "timetree:<이메일>" | "notion:<계정 이름>" | "anthropic"
// 명령줄(`security`)로 넘기지 않고 Security 프레임워크(keyring)를 직접 호출 → ps에 비밀이 보이지 않음
use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "dev.hmc.baro";

pub trait Store {
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    // 항목이 없어도 성공
    fn delete(&self, key: &str) -> Result<(), String>;
}

// 실제 키체인. 설정을 자주 읽으므로 한 번 읽은 값(없음 포함)은 메모리에 둠 (키체인 호출·권한 창 최소화)
pub struct Keychain;

static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

fn cache() -> std::sync::MutexGuard<'static, Option<HashMap<String, Option<String>>>> {
    CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(target_os = "macos")]
fn entry(key: &str) -> Result<keyring::Entry, String> { keyring::Entry::new(SERVICE, key).map_err(|e| e.to_string()) }

impl Store for Keychain {
    #[cfg(target_os = "macos")]
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        if let Some(v) = cache().get_or_insert_with(HashMap::new).get(key) { return Ok(v.clone()); }
        match entry(key)?.get_password() {
            Ok(v) => { cache().get_or_insert_with(HashMap::new).insert(key.to_string(), Some(v.clone())); Ok(Some(v)) }
            Err(keyring::Error::NoEntry) => { cache().get_or_insert_with(HashMap::new).insert(key.to_string(), None); Ok(None) }
            Err(e) => Err(e.to_string()),
        }
    }
    #[cfg(target_os = "macos")]
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        entry(key)?.set_password(value).map_err(|e| e.to_string())?;
        cache().get_or_insert_with(HashMap::new).insert(key.to_string(), Some(value.to_string()));
        Ok(())
    }
    #[cfg(target_os = "macos")]
    fn delete(&self, key: &str) -> Result<(), String> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => { cache().get_or_insert_with(HashMap::new).insert(key.to_string(), None); Ok(()) }
            Err(e) => Err(e.to_string()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn get(&self, _key: &str) -> Result<Option<String>, String> { Err("키체인은 macOS에서만 지원해요".into()) }
    #[cfg(not(target_os = "macos"))]
    fn set(&self, _key: &str, _value: &str) -> Result<(), String> { Err("키체인은 macOS에서만 지원해요".into()) }
    #[cfg(not(target_os = "macos"))]
    fn delete(&self, _key: &str) -> Result<(), String> { Err("키체인은 macOS에서만 지원해요".into()) }
}

// 테스트용 메모리 저장소. fail이 true면 모든 호출이 실패
#[cfg(test)]
#[derive(Default)]
pub struct Fake { pub map: Mutex<HashMap<String, String>>, pub fail: std::sync::atomic::AtomicBool }

#[cfg(test)]
impl Store for Fake {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        if self.fail.load(std::sync::atomic::Ordering::Relaxed) { return Err("fake 실패".into()); }
        Ok(self.map.lock().unwrap().get(key).cloned())
    }
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        if self.fail.load(std::sync::atomic::Ordering::Relaxed) { return Err("fake 실패".into()); }
        self.map.lock().unwrap().insert(key.to_string(), value.to_string());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        if self.fail.load(std::sync::atomic::Ordering::Relaxed) { return Err("fake 실패".into()); }
        self.map.lock().unwrap().remove(key);
        Ok(())
    }
}
