use crate::NativeKey;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

fn dispatch(event: u32, arg: u32) -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    static STATE: Mutex<NativeKey> = Mutex::new(NativeKey::new());
    let mut state = STATE.lock().unwrap_or_else(|error| error.into_inner());
    let now_ms =
        u64::try_from(START.get_or_init(Instant::now).elapsed().as_millis()).unwrap_or(u64::MAX);
    state.event(event, arg, now_ms)
}

/// The NativeKey dynamic library entry point. Uses the version 5
/// [event protocol](crate::protocol) and one shared picker per loaded library.
#[unsafe(no_mangle)]
pub extern "system" fn native_key_context_hotkey_v5(event: u32, arg: u32) -> u32 {
    dispatch(event, arg)
}

/// Compatibility export for existing hosts. It uses the same state and event
/// protocol as [`native_key_context_hotkey_v5`].
#[unsafe(no_mangle)]
pub extern "system" fn victory_context_hotkey_v5(event: u32, arg: u32) -> u32 {
    dispatch(event, arg)
}
