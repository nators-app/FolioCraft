//! 윈도우 작업 묶음: PAS 가 어떻게 끝나든(강제 종료 포함) 바깥 프로그램과 그 자식까지 함께 끝나게 함.
//! 다른 PC(시험)에서는 아무것도 하지 않음 — 입력이 닫히면 프로그램이 스스로 끝남.
#[cfg(not(windows))]
pub struct Job;
#[cfg(not(windows))]
impl Job { pub fn hold(_: &std::process::Child) -> Option<Job> { None } }

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct Basic { per_process: i64, per_job: i64, flags: u32, min_ws: usize, max_ws: usize, active: u32, affinity: usize, priority: u32, sched: u32 }
    #[repr(C)]
    #[derive(Default)]
    struct Extended { basic: Basic, io: [u64; 6], process_mem: usize, job_mem: usize, peak_process: usize, peak_job: usize }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attr: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, class: i32, info: *const c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    const EXTENDED: i32 = 9;
    const KILL_ON_CLOSE: u32 = 0x2000;
    pub struct Job(*mut c_void);
    // 손잡이는 만든 곳에서만 닫음
    unsafe impl Send for Job {}
    impl Job {
        pub fn hold(c: &std::process::Child) -> Option<Job> {
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() { return None; }
                let j = Job(h);
                let mut e = Extended::default();
                e.basic.flags = KILL_ON_CLOSE;
                if SetInformationJobObject(h, EXTENDED, &e as *const Extended as *const c_void, std::mem::size_of::<Extended>() as u32) == 0 { return None; }
                if AssignProcessToJobObject(h, c.as_raw_handle() as *mut c_void) == 0 { return None; }
                Some(j)
            }
        }
    }
    impl Drop for Job { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(std::mem::size_of::<Extended>() == 144);
}
#[cfg(windows)]
pub use win::Job;
