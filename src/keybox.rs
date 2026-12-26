//! v2.6.28 API 키를 다른 PC로 옮기는 잠근 파일. 작가님 결정 「키는 권하는 방식으로」: 키는 이 PC의 자격 증명 관리자에만 두고, 옮길 때만 비밀번호로 잠근 파일
//! 웹 체험판과 서로 열림: {"FolioCraft키":1,"방법":"PBKDF2-SHA256/AES-256-GCM","횟수","소금":base64 16바이트,"iv":base64 12바이트,"글":base64(잠근 글 + 확인 16바이트)}
//! 「글」을 풀면 {"claude":"…","gemini":"…","openai":"…","grok":"…"}. 오류 글에는 키도 비밀번호도 넣지 않음
use aes_gcm::aead::{rand_core::RngCore, Aead, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use pas_ai::key::Secret;
use serde_json::{json, Value};

const HOW: &str = "PBKDF2-SHA256/AES-256-GCM";
const ROUNDS: u32 = 600_000;
pub const PASS_MIN: usize = 8;
const FILE_MAX: usize = 64 * 1024;

/// 쓰고 나면 지우는 글
struct Wipe(Vec<u8>);
impl Drop for Wipe { fn drop(&mut self) { for b in self.0.iter_mut() { unsafe { std::ptr::write_volatile(b, 0) } } } }

fn lock_of(pass: &str, salt: &[u8], n: u32) -> Aes256Gcm {
    let mut k = Wipe(vec![0u8; 32]);
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(pass.as_bytes(), salt, n, &mut k.0);
    Aes256Gcm::new_from_slice(&k.0).expect("32바이트")
}
pub fn seal(pass: &str, keys: &[(&str, Secret)]) -> Result<String, String> {
    if pass.chars().count() < PASS_MIN { return Err(format!("비밀번호는 {}자 이상으로 적어 주세요.", PASS_MIN)); }
    if keys.is_empty() { return Err("이 PC에 넣어 둔 API 키가 없습니다.".into()); }
    // 키에는 따옴표 · 역슬래시가 있을 수 있어 하나씩 json 글로 바꿈
    let mut t = Wipe(Vec::with_capacity(8192));
    t.0.push(b'{');
    for (i, (p, s)) in keys.iter().enumerate() {
        if i > 0 { t.0.push(b','); }
        t.0.extend_from_slice(format!("\"{}\":", p).as_bytes());
        serde_json::to_writer(&mut t.0, s.get()).map_err(|_| "키를 잠그지 못했습니다".to_string())?;
    }
    t.0.push(b'}');
    let (mut salt, mut iv) = ([0u8; 16], [0u8; 12]);
    OsRng.try_fill_bytes(&mut salt).and_then(|_| OsRng.try_fill_bytes(&mut iv)).map_err(|_| "키를 잠그지 못했습니다".to_string())?;
    let c = lock_of(pass, &salt, ROUNDS).encrypt(Nonce::from_slice(&iv), t.0.as_slice()).map_err(|_| "키를 잠그지 못했습니다".to_string())?;
    Ok(serde_json::to_string_pretty(&json!({"FolioCraft키": 1, "방법": HOW, "횟수": ROUNDS, "소금": B64.encode(salt), "iv": B64.encode(iv), "글": B64.encode(c)})).unwrap_or_default())
}
/// 풀어서 (회사, 키). 모르는 회사도 그대로 돌려줌
pub fn open(pass: &str, text: &str) -> Result<Vec<(String, Secret)>, String> {
    let not = || "FolioCraft에서 꺼낸 키 파일이 아닙니다.".to_string();
    if text.len() > FILE_MAX { return Err(not()); }
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| not())?;
    match v["FolioCraft키"].as_u64() { Some(1) => {} Some(_) => return Err("더 새로운 버전에서 꺼낸 파일입니다. 프로그램을 업데이트해 주세요.".into()), None => return Err(not()) }
    let part = |k: &str| v[k].as_str().and_then(|t| B64.decode(t).ok());
    let (Some(salt), Some(iv), Some(c)) = (part("소금"), part("iv"), part("글")) else { return Err(not()) };
    // 횟수가 너무 크면 프로그램이 멈춘 듯 보이므로 받지 않음
    let n = v["횟수"].as_u64().filter(|n| (100_000..=5_000_000).contains(n)).ok_or_else(not)? as u32;
    if v["방법"] != HOW || salt.len() != 16 || iv.len() != 12 { return Err(not()); }
    let t = Wipe(lock_of(pass, &salt, n).decrypt(Nonce::from_slice(&iv), c.as_slice()).map_err(|_| "비밀번호가 다르거나 파일이 바뀌었습니다.".to_string())?);
    let m: std::collections::BTreeMap<String, String> = serde_json::from_slice(&t.0).map_err(|_| not())?;
    let mut out = vec![];
    for (p, k) in m { let k = Wipe(k.into_bytes()); if let Some(s) = std::str::from_utf8(&k.0).ok().and_then(|k| Secret::new(k).ok()) { out.push((p, s)); } }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(s: &str) -> Secret { Secret::new(s).unwrap() }
    #[test]
    fn seals_and_opens() {
        let t = seal("긴 비밀번호 하나", &[("claude", k("sk-fake-\"\\-0017")), ("grok", k("xai-fake-0018"))]).unwrap();
        assert!(!t.contains("fake") && !t.contains("claude") && !t.contains("비밀번호"));
        let l = open("긴 비밀번호 하나", &t).unwrap();
        assert_eq!(l.iter().map(|x| (x.0.as_str(), x.1.get())).collect::<Vec<_>>(), [("claude", "sk-fake-\"\\-0017"), ("grok", "xai-fake-0018")]);
        assert_ne!(t, seal("긴 비밀번호 하나", &[("claude", k("sk-fake-\"\\-0017")), ("grok", k("xai-fake-0018"))]).unwrap(), "소금이 늘 다름");
        assert_eq!(open("다른 비밀번호", &t).err().unwrap(), "비밀번호가 다르거나 파일이 바뀌었습니다.");
        let mut v: Value = serde_json::from_str(&t).unwrap();
        v["횟수"] = json!(4_000_000_000u64); assert!(open("긴 비밀번호 하나", &v.to_string()).is_err());
        v["FolioCraft키"] = json!(2); assert!(open("긴 비밀번호 하나", &v.to_string()).err().unwrap().contains("업데이트"));
        assert!(seal("짧음", &[("claude", k("sk-fake-0017"))]).is_err() && seal("긴 비밀번호 하나", &[]).is_err() && open("x", "[]").is_err() && open("x", "글").is_err());
    }
}
