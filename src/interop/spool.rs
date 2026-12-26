//! 그림 자료를 두는 곳 — 200~300장 문서의 그림을 모두 메모리에 두지 않게 임시 파일 하나에 이어 적고, 쓸 때 하나씩 꺼냄
use crate::pdfjob::Tmp;
use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// 그림 하나의 자료: 메모리에 그대로, 또는 임시 파일의 (자리, 길이)
pub enum Raw { Mem(Vec<u8>), Disk(Arc<Spool>, u64, usize) }
impl Raw {
    pub fn len(&self) -> usize { match self { Raw::Mem(b) => b.len(), Raw::Disk(_, _, n) => *n } }
    /// 꺼냄. 임시 파일을 읽지 못하면 빈 것을 주고 적어 둠: 파일을 다 쓴 뒤 lost()가 알려 내보내기를 멈춤
    pub fn get(&self) -> Cow<'_, [u8]> { match self { Raw::Mem(b) => Cow::Borrowed(b), Raw::Disk(s, at, n) => Cow::Owned(s.read(*at, *n).unwrap_or_else(|| { LOST.with(|l| l.set(true)); vec![] })) } }
}
thread_local! { static LOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// 이 만들기에서 임시 파일을 읽지 못한 적이 있으면 그 까닭 (한 번 묻고 비움)
pub fn lost() -> Result<(), String> { if LOST.with(|l| l.replace(false)) { Err("임시 폴더에 둔 그림을 다시 읽지 못해 멈췄습니다. 빈 그림이 든 파일은 만들지 않았습니다. 디스크에 빈 자리가 있는지 확인하고 다시 눌러 주세요".into()) } else { Ok(()) } }
/// 임시 파일 하나. 다 쓰면 닫고 지움 (f가 먼저 닫힌 뒤 지워지는 차례)
pub struct Spool { f: Mutex<(File, u64)>, _tmp: Tmp }
static NO: AtomicU32 = AtomicU32::new(0);
impl Spool {
    /// 임시 파일을 만들지 못하면 None (그때는 예전처럼 메모리에)
    pub fn new() -> Option<Arc<Spool>> {
        let p = std::env::temp_dir().join(format!("pas_그림_{}_{}.tmp", std::process::id(), NO.fetch_add(1, Ordering::Relaxed)));
        let f = File::options().read(true).write(true).create(true).truncate(true).open(&p).ok()?;
        Some(Arc::new(Spool { f: Mutex::new((f, 0)), _tmp: Tmp(p) }))
    }
    /// 메모리의 자료를 임시 파일로 옮김. 적지 못하면(디스크가 가득 참 등) 메모리에 그대로 둠
    pub fn keep(self: &Arc<Self>, r: Raw) -> Raw {
        let Raw::Mem(b) = r else { return r }; let Ok(mut g) = self.f.lock() else { return Raw::Mem(b) }; let at = g.1;
        if g.0.seek(SeekFrom::Start(at)).and_then(|_| g.0.write_all(&b)).is_err() { return Raw::Mem(b); }
        g.1 = at + b.len() as u64; Raw::Disk(self.clone(), at, b.len())
    }
    fn read(&self, at: u64, n: usize) -> Option<Vec<u8>> { let mut g = self.f.lock().ok()?; g.0.seek(SeekFrom::Start(at)).ok()?; let mut b = vec![0; n]; g.0.read_exact(&mut b).ok()?; Some(b) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn goes_out_and_comes_back() {
        let s = Spool::new().unwrap(); let p = s._tmp.0.clone();
        let l: Vec<Raw> = (1..5u8).map(|i| s.keep(Raw::Mem(vec![i; i as usize * 1000]))).collect();
        for i in [3usize, 0, 2, 1, 3] { assert!(matches!(l[i], Raw::Disk(..))); assert_eq!(l[i].get().to_vec(), vec![i as u8 + 1; (i + 1) * 1000]); }
        assert!(lost().is_ok()); s.f.lock().unwrap().0.set_len(500).unwrap(); assert!(l[2].get().is_empty()); assert!(lost().is_err() && lost().is_ok(), "못 읽으면 알림");
        drop(s); assert!(p.exists()); drop(l); assert!(!p.exists(), "다 쓰면 지움");
    }
}
