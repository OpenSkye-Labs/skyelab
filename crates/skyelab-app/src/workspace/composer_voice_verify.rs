//! Debug builds only: `SKYELAB_VERIFY_DICTATION=<words>` stands in for Apple's recognizer, so `/loop-verify-ui` can
//! show the composer while dictating. It hears `<words>` once, on device, and never turns the microphone on.

use super::{Listening, Recognizer};
use skyelab_speech_sys::{Capability, Event, Refusal};

pub(super) struct Verify(pub String);

struct Silent;

impl Listening for Silent {
    fn on_device(&self) -> bool {
        true
    }
    fn stop(&self) {}
}

impl Recognizer for Verify {
    fn authorize(&self, done: Box<dyn FnOnce(Result<(), Refusal>) + Send>) {
        done(Ok(()));
    }
    fn probe(&self) -> Result<Capability, Refusal> {
        Ok(Capability {
            locale: "en-US".into(),
            on_device: true,
        })
    }
    fn start(&self, sink: Box<dyn Fn(Event) + Send + Sync>) -> Result<Box<dyn Listening>, String> {
        let words = self.0.clone();
        std::thread::spawn(move || {
            sink(Event::Heard {
                words,
                is_final: false,
            })
        });
        Ok(Box::new(Silent))
    }
}

/// The verify recognizer, when a debug build is asked for one.
pub(super) fn from_env() -> Option<Verify> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("SKYELAB_VERIFY_DICTATION").ok().map(Verify)
}
