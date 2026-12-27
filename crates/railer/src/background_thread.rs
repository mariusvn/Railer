//! Long work on several processor cores must not freeze the other programs of the computer, such as a
//! video player.

/// For a thread that prepares data: the frames of the game and the other programs go first.
#[cfg(windows)]
pub fn give_way() {
    // Windows raises the program in front by two: one step lower would still pass before the others.
    const THREAD_PRIORITY_LOWEST: i32 = -2;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
    }

    // SAFETY: the handle is that of the running thread, always valid. A failure only leaves the usual
    // priority.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

#[cfg(not(windows))]
pub fn give_way() {}
