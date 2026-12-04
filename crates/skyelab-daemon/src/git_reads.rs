//! At most [`MAX_PER_DEVICE`] diff reads (`changes`, `file_diff`, 1.12) in flight per device: each runs git over the
//! whole repo here, and a device that polls, retries or reconnects must not pile them up. One more is refused at once
//! with `too_many_requests`; the client's next poll asks again.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use skyelab_protocol::{ErrorCode, RpcError};

pub(crate) const MAX_PER_DEVICE: usize = 2;

fn in_flight() -> &'static Mutex<HashMap<String, usize>> {
    static MAP: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
    MAP.get_or_init(Mutex::default)
}

/// A device's diff read while it runs; dropping it frees the place.
pub(crate) struct Slot(String);

/// A place for one more diff read by `device` (its key hash), or the refusal.
pub(crate) fn take(device: &str) -> Result<Slot, RpcError> {
    let mut map = in_flight().lock().unwrap_or_else(PoisonError::into_inner);
    let n = map.entry(device.to_owned()).or_default();
    if *n >= MAX_PER_DEVICE {
        return Err(RpcError::new(
            ErrorCode::TooManyRequests,
            "this machine is still reading the last changes for this device",
        ));
    }
    *n += 1;
    Ok(Slot(device.to_owned()))
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut map = in_flight().lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = map.get_mut(&self.0) {
            *n -= 1;
            if *n == 0 {
                map.remove(&self.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_gets_two_places_and_another_device_its_own() {
        let (a1, a2) = (take("a").expect("first"), take("a").expect("second"));
        assert_eq!(
            take("a").err().map(|e| e.code),
            Some(ErrorCode::TooManyRequests)
        );
        let _b = take("b").expect("another device");
        drop(a1);
        let _a3 = take("a").expect("a place freed");
        drop(a2);
    }
}
