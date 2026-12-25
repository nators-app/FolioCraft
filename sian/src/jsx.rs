//! 곁들인 JS 조각을 함수로 — 화면 보안 머리(CSP)가 있으면 글을 바로 함수로 만드는 것(new Function)이 막히므로,
//! 화면을 만들 때 적어 둔 표(meta pas-nonce)를 단 <script>로 넣고 그 함수를 꺼내 씀. 표가 없는 화면에서도 같은 길
use super::*;

/// name = 조각마다 다른 이름, args = "a,b", body = 함수 속
pub fn func(name: &str, args: &str, body: &str) -> Option<Function> {
    let g = format!("__pasFn_{}", name);
    let get = || Reflect::get(&win(), &g.as_str().into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    if let Some(f) = get() { return Some(f); }
    let s = create("script", "");
    if let Some(n) = q("meta[name=pas-nonce]").and_then(|m| m.get_attribute("content")).filter(|n| !n.is_empty()) { s.set_attribute("nonce", &n).ok(); }
    s.set_text_content(Some(&format!("window.{}=function({}){{{}\n}};", g, args, body)));
    q("head")?.append_child(&s).ok()?;
    s.remove();
    get()
}
