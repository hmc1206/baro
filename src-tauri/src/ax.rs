// 손쉬운 사용(AX) API로 다른 앱의 정보 읽기: macOS Dock의 알림 숫자, 앱의 창 목록과 창 꺼내기
// 권한(손쉬운 사용)이 없으면 빈 값이 나오므로, 필요한 곳에서 system::need_ax로 먼저 확인
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CFURL};
use std::ffi::c_void;
use std::ptr::NonNull;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementCopyAttributeValue(el: &CFType, attr: &CFString, out: *mut *mut CFType) -> i32;
    fn AXUIElementSetAttributeValue(el: &CFType, attr: &CFString, value: &CFType) -> i32;
    fn AXUIElementPerformAction(el: &CFType, action: &CFString) -> i32;
    fn AXUIElementSetMessagingTimeout(el: &CFType, seconds: f32) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> *mut CFType;
    fn AXValueGetValue(v: &CFType, kind: u32, out: *mut c_void) -> bool;
}

type El = CFRetained<CFType>;

// 멈춘 앱을 오래 기다리지 않게 응답 제한 시간을 둠
fn app(pid: i32) -> Option<El> {
    // SAFETY: Create 규칙이라 돌려받은 참조는 우리가 소유함
    let el = unsafe { CFRetained::from_raw(NonNull::new(AXUIElementCreateApplication(pid))?) };
    unsafe { AXUIElementSetMessagingTimeout(&el, 0.5) };
    Some(el)
}

fn get(el: &CFType, attr: &str) -> Option<El> {
    let mut out = std::ptr::null_mut();
    // SAFETY: Copy 규칙이라 성공하면 out은 우리가 소유하는 참조
    let err = unsafe { AXUIElementCopyAttributeValue(el, &CFString::from_str(attr), &mut out) };
    let v = NonNull::new(out).map(|p| unsafe { CFRetained::from_raw(p) });
    if err == 0 { v } else { None }
}

fn text(el: &CFType, attr: &str) -> String { get(el, attr).and_then(|v| v.downcast_ref::<CFString>().map(|s| s.to_string())).unwrap_or_default() }
fn flag(el: &CFType, attr: &str) -> bool { get(el, attr).and_then(|v| v.downcast_ref::<CFBoolean>().map(|b| b.as_bool())).unwrap_or(false) }
fn list(el: &CFType, attr: &str) -> Vec<El> {
    let Some(a) = get(el, attr).and_then(|v| v.downcast::<CFArray>().ok()) else { return vec![] };
    // SAFETY: AX가 돌려주는 배열의 원소는 모두 CF 객체
    unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(a) }.to_vec()
}

// 위치(AXPosition)와 크기(AXSize)는 둘 다 f64 두 개. 주 모니터 왼쪽 위가 0인 포인트 좌표
const POINT: u32 = 1;
const SIZE: u32 = 2;
fn pair(el: &CFType, attr: &str, kind: u32) -> Option<(f64, f64)> {
    let (v, mut out) = (get(el, attr)?, [0f64; 2]);
    // SAFETY: CGPoint·CGSize는 f64 두 개. 종류가 다르면 false를 돌려주고 쓰지 않음
    unsafe { AXValueGetValue(&v, kind, out.as_mut_ptr().cast()) }.then_some((out[0], out[1]))
}
fn set_pair(el: &CFType, attr: &str, kind: u32, v: (f64, f64)) {
    let raw = [v.0, v.1];
    // SAFETY: Create 규칙이라 돌려받은 참조는 우리가 소유함
    unsafe {
        let Some(p) = NonNull::new(AXValueCreate(kind, raw.as_ptr().cast())) else { return };
        AXUIElementSetAttributeValue(el, &CFString::from_str(attr), &CFRetained::from_raw(p));
    }
}

// 화면이나 창의 자리: x, y, 너비, 높이 (포인트)
pub type Rect = (f64, f64, f64, f64);
fn rect(el: &CFType) -> Option<Rect> {
    let ((x, y), (w, h)) = (pair(el, "AXPosition", POINT)?, pair(el, "AXSize", SIZE)?);
    Some((x, y, w, h))
}
// 창은 가운데가 있는 화면에 속함
fn inside(w: Rect, area: Rect) -> bool {
    let (cx, cy) = (w.0 + w.2 / 2.0, w.1 + w.3 / 2.0);
    cx >= area.0 && cx < area.0 + area.2 && cy >= area.1 && cy < area.1 + area.3
}
// 옮길 자리: 크기는 그대로(화면보다 크면 줄임), 화면 가운데
fn placed(w: Rect, area: Rect) -> Rect {
    let (ww, hh) = (w.2.min(area.2), w.3.min(area.3));
    ((area.0 + (area.2 - ww) / 2.0).round(), (area.1 + (area.3 - hh) / 2.0).round(), ww, hh)
}
// 전체 화면 창은 옮길 수 없어서 그대로 둠
fn move_into(el: &CFType, area: Rect) {
    let Some(old) = rect(el) else { return };
    if inside(old, area) || flag(el, "AXFullScreen") { return; }
    let new = placed(old, area);
    if (new.2, new.3) != (old.2, old.3) { set_pair(el, "AXSize", SIZE, (new.2, new.3)); }
    set_pair(el, "AXPosition", POINT, (new.0, new.1));
}

// macOS Dock 아이콘에 붙은 알림 표시: (앱 경로, "3" 같은 글). Dock을 숨겨 둬도 읽힘
pub fn badges(dock_pid: i32) -> Vec<(String, String)> {
    let Some(dock) = app(dock_pid) else { return vec![] };
    list(&dock, "AXChildren").iter().flat_map(|l| list(l, "AXChildren")).filter_map(|item| {
        let label = text(&item, "AXStatusLabel");
        if label.is_empty() { return None; }
        let path = get(&item, "AXURL")?.downcast_ref::<CFURL>()?.to_file_path()?;
        Some((path.to_string_lossy().into_owned(), label))
    }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win { pub index: usize, pub title: String, pub minimized: bool }

// 일반 창인지: 최소화 버튼이 있는 창 (툴바·팝업·바탕화면은 없음)
// 종류(AXSubrole)로는 못 가림: ⌘H로 가린 앱과 최소화한 창은 AXDialog로 나옴
fn normal(el: &CFType) -> bool { get(el, "AXMinimizeButton").is_some() }

// 앱의 창. 보조 창은 빼고, 최소화한 창은 늘 넣음
// 다른 데스크탑(Space)에 있는 창은 macOS가 알려 주지 않음
fn wins(app: &CFType) -> Vec<(Win, El)> {
    list(app, "AXWindows").into_iter().enumerate().filter_map(|(index, el)| {
        let minimized = flag(&el, "AXMinimized");
        if !minimized && !normal(&el) { return None; }
        Some((Win { index, title: text(&el, "AXTitle"), minimized }, el))
    }).collect()
}

pub fn windows(pid: i32) -> Vec<Win> { app(pid).map(|a| wins(&a).into_iter().map(|(w, _)| w).collect()).unwrap_or_default() }

// 메뉴를 연 사이 순서가 바뀔 수 있어서, 제목이 같은 창 중 순서까지 같은 것을 먼저 고름
fn find(all: &[Win], index: usize, title: &str) -> Option<usize> {
    all.iter().position(|w| w.index == index && w.title == title).or_else(|| all.iter().position(|w| w.title == title))
}

// 펼치고(최소화했으면) area 화면으로 옮겨 맨 앞으로
fn raise(app: &CFType, el: &CFType, minimized: bool, area: Option<Rect>) -> Result<(), String> {
    let set = |el: &CFType, attr: &str, on: bool| unsafe { AXUIElementSetAttributeValue(el, &CFString::from_str(attr), CFBoolean::new(on)) };
    // 최소화한 채로 옮겨야 다른 화면에 잠깐 나왔다 옮겨지지 않음. 못 옮기는 앱도 있어 펼친 뒤 한 번 더 확인
    if let Some(a) = area { move_into(el, a); }
    let err = if minimized { set(el, "AXMinimized", false) } else { 0 };
    if let (true, Some(a)) = (minimized, area) { move_into(el, a); }
    if flag(app, "AXHidden") { set(app, "AXHidden", false); }
    set(el, "AXMain", true);
    // Baro 줄을 누른 클릭 때문에 Baro가 뒤늦게 맨 앞을 가져갈 수 있어 잠깐 뒤 다시 확인 (펼치는 동안은 더 오래)
    for _ in 0..(if minimized { 5 } else { 2 }) {
        if !flag(app, "AXFrontmost") {
            set(app, "AXFrontmost", true);
            // SAFETY: 살아 있는 AX 요소와 CF 값만 넘김
            unsafe { AXUIElementPerformAction(el, &CFString::from_str("AXRaise")) };
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // 이미 맨 앞인 앱이면 위에서 건너뛰므로, 고른 창을 앱의 맨 앞 창으로
    unsafe { AXUIElementPerformAction(el, &CFString::from_str("AXRaise")) };
    if err == 0 { Ok(()) } else { Err(format!("창을 펼치지 못했어요 ({err})")) }
}

// 꺼낼 창 고르기: 이 화면에 있는 창 → 다른 화면에 있는 창 → 최소화한 창. (이 화면에 있음, 최소화) 목록에서 순서를 돌려줌
fn choose(all: &[(bool, bool)]) -> Option<usize> {
    all.iter().position(|&(here, min)| here && !min).or_else(|| all.iter().position(|&(_, min)| !min)).or(if all.is_empty() { None } else { Some(0) })
}

// 켜진 앱의 창 하나를 area 화면으로 가져와 맨 앞으로. 가져올 창이 없으면 false (창이 없거나, 다른 화면의 전체 화면 창)
pub fn bring(pid: i32, area: Rect) -> bool {
    let Some(a) = app(pid) else { return false };
    let all = wins(&a);
    let here: Vec<(bool, bool)> = all.iter().map(|(w, el)| (rect(el).is_some_and(|r| inside(r, area)), w.minimized)).collect();
    let Some(i) = choose(&here) else { return false };
    if !here[i].0 && flag(&all[i].1, "AXFullScreen") { return false; }
    raise(&a, &all[i].1, all[i].0.minimized, Some(area)).is_ok()
}

// 방금 연 앱의 맨 앞 창을 area 화면으로. 아직 창이 없으면 false
pub fn settle(pid: i32, area: Rect) -> bool {
    let Some(w) = app(pid).and_then(|a| get(&a, "AXMainWindow")) else { return false };
    if !normal(&w) { return false; }
    move_into(&w, area);
    true
}

// 고른 창을 area 화면으로 옮겨 맨 앞으로
pub fn focus(pid: i32, index: usize, title: &str, area: Option<Rect>) -> Result<(), String> {
    let a = app(pid).ok_or("앱을 찾을 수 없어요")?;
    let (all, els): (Vec<Win>, Vec<El>) = wins(&a).into_iter().unzip();
    let i = find(&all, index, title).ok_or("창을 찾을 수 없어요. 닫힌 것 같아요")?;
    raise(&a, &els[i], all[i].minimized, area)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_same_window_even_if_order_changed() {
        let w = |index, title: &str| Win { index, title: title.into(), minimized: false };
        let all = [w(0, "메모"), w(2, "제목 없음"), w(3, "제목 없음")];
        assert_eq!(find(&all, 3, "제목 없음"), Some(2)); // 제목이 같으면 순서로 구분
        assert_eq!(find(&all, 5, "메모"), Some(0));      // 순서가 바뀌었으면 제목으로
        assert_eq!(find(&all, 0, "닫힌 창"), None);       // 엉뚱한 창을 꺼내지 않음
    }

    #[test]
    fn moves_window_to_center_and_shrinks_if_too_big() {
        let area = (1920.0, 25.0, 1440.0, 875.0);
        assert!(!inside((100.0, 100.0, 800.0, 600.0), area));
        assert_eq!(placed((100.0, 100.0, 800.0, 600.0), area), (2240.0, 163.0, 800.0, 600.0));
        assert_eq!(placed((0.0, 25.0, 1920.0, 1175.0), area), area);
        assert!(inside(placed((100.0, 100.0, 800.0, 600.0), area), area));
    }

    #[test]
    fn prefers_window_already_on_this_screen() {
        assert_eq!(choose(&[(false, false), (true, false)]), Some(1));
        assert_eq!(choose(&[(true, true), (false, false)]), Some(1)); // 최소화한 창보다 펼쳐진 창
        assert_eq!(choose(&[(false, true)]), Some(0));
        assert_eq!(choose(&[]), None);
    }
}
