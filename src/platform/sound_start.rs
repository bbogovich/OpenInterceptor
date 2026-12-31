//! # macOS: starting the sound output without risking the game
//!
//! macroquad opens the sound output while it opens the window. Its sound library (quad-snd)
//! calls Apple's `AudioQueueStart` and *asserts* that it worked. When the computer is very busy,
//! or its sound output is just changing, macOS now and then refuses, and that assertion would
//! end the whole game before its first picture. A game without sound is better than no game.
//!
//! The library offers no setting for this, so the call itself is guarded. The program defines
//! a function with the same C name. The linker takes a symbol the program defines before one
//! from a system framework, so the library calls ours, and ours calls Apple's: a few times in
//! a row, then once a second from a thread of its own while the game runs silently.
//!
//! **Rust notes.** `#[no_mangle]` keeps the function's plain name for the linker; `extern "C"`
//! makes it callable the way C calls functions.

use std::ffi::{c_char, c_void};
use std::time::Duration;

/// What Apple's function takes and returns (0 is success).
type Start = unsafe extern "C" fn(*mut c_void, *const c_void) -> i32;

extern "C" {
    /// Looks a function up by its name in the libraries that are loaded.
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// "Search the libraries after this one": finds Apple's function and not the one below.
const RTLD_NEXT: *mut c_void = -1isize as *mut c_void;

/// Tries at once, a moment apart: most refusals are over within a tenth of a second.
const AT_ONCE: (u32, Duration) = (6, Duration::from_millis(50));
/// Tries in the background after that, while the game is already running.
const LATER: (u32, Duration) = (120, Duration::from_secs(1));

/// Calls `start` until it returns 0, at most `tries` times with `wait` between them.
/// Returns the last answer.
fn insist((tries, wait): (u32, Duration), mut start: impl FnMut() -> i32) -> i32 {
    let mut answer = start();
    for _ in 1..tries {
        if answer == 0 {
            break;
        }
        std::thread::sleep(wait);
        answer = start();
    }
    answer
}

/// Stands in for Apple's `AudioQueueStart`. Always reports success, because the only caller
/// ends the program otherwise.
///
/// # Safety
/// `queue` must be a valid audio queue that is never disposed of, and `time` null or valid
/// during the call: what quad-snd, the only caller, does.
#[no_mangle]
pub unsafe extern "C" fn AudioQueueStart(queue: *mut c_void, time: *const c_void) -> i32 {
    // SAFETY: the name is a constant that ends in a zero byte.
    let found = unsafe { dlsym(RTLD_NEXT, c"AudioQueueStart".as_ptr()) };
    if found.is_null() {
        eprintln!("sound: AudioQueueStart was not found; the game runs without sound");
        return 0;
    }
    // SAFETY: Apple's function of this name has had exactly this signature since macOS 10.5.
    let real: Start = unsafe { std::mem::transmute::<*mut c_void, Start>(found) };
    // SAFETY: the caller's own arguments are handed on.
    let answer = insist(AT_ONCE, || unsafe { real(queue, time) });
    if answer != 0 {
        eprintln!("sound: the output did not start (error {answer}); trying again in the background");
        // (A raw pointer may not cross to another thread; its address as a number may.)
        let queue = queue as usize;
        std::thread::spawn(move || {
            // SAFETY: the queue lives as long as the program, and audio queues may be used from
            // any thread. Null is a valid time: "as soon as possible".
            let answer = insist(LATER, || unsafe { real(queue as *mut c_void, std::ptr::null()) });
            match answer {
                0 => eprintln!("sound: the output has started"),
                _ => eprintln!("sound: given up (error {answer}); the game runs without sound"),
            }
        });
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_start_is_tried_again_and_then_left() {
        let tries = |good: u32| {
            let mut n = 0;
            let answer = insist((4, Duration::ZERO), || {
                n += 1;
                if n >= good {
                    0
                } else {
                    -66681
                }
            });
            (n, answer)
        };
        assert_eq!(tries(1), (1, 0), "a start that works is not repeated");
        assert_eq!(tries(3), (3, 0));
        assert_eq!(tries(9), (4, -66681), "it ends, and says why");
    }
}
