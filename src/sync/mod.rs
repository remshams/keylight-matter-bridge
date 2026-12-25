//! Keeps Home and one light in the same state.
//!
//! Home's side of the bridge runs on one thread and must never wait for a light, so each
//! light gets a thread of its own that does the talking. Both share an [`Agreement`],
//! which decides what happens next.

mod agreement;

use std::fmt::Display;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use log::{Level, debug, log, warn};

use crate::light::{LightChange, LightState};
use agreement::{Agreement, Job, News, Next, Revision};
pub use agreement::{Aspect, Reachability};

/// How important changes of brightness and color are in the log. A fade makes many of them,
/// and Adaptive Lighting changes the color all day.
const FADING: Level = Level::Debug;

/// How to talk to a light.
pub trait Connection {
    type Error: Display;

    fn read(&self) -> Result<LightState, Self::Error>;
    fn write(&self, change: LightChange) -> Result<(), Self::Error>;
    fn identify(&self) -> Result<(), Self::Error>;
}

/// Keeps Home and one light in sync. Clones share the same light.
#[derive(Clone)]
pub struct LightSync {
    shared: Arc<Shared>,
}

struct Shared {
    name: String,
    agreement: Mutex<Agreement>,
    work: Condvar,
    /// One per [`Aspect`]: Home has to look at it again.
    signals: [(Sender<()>, Receiver<()>); Aspect::ALL.len()],
}

impl LightSync {
    pub fn new(name: &str, read_interval: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                name: name.to_owned(),
                agreement: Mutex::new(Agreement::new(Instant::now(), read_interval)),
                work: Condvar::new(),
                signals: std::array::from_fn(|_| async_channel::bounded(1)),
            }),
        }
    }

    /// What Home should show, once the light has answered for the first time.
    pub fn home(&self) -> Option<LightState> {
        self.agreement().home()
    }

    pub fn reachability(&self) -> Reachability {
        self.agreement().reachability()
    }

    pub fn change_from_home(&self, change: LightChange) {
        self.agreement().change_from_home(change, Instant::now());
        self.shared.work.notify_one();
    }

    pub fn identify(&self) {
        self.agreement().identify();
        self.shared.work.notify_one();
    }

    /// Waits until Home has to look at this aspect again.
    pub async fn changed(&self, aspect: Aspect) {
        let (_, raised) = &self.shared.signals[aspect as usize];
        raised.recv().await.expect("the sender lives as long");
    }

    /// Makes Home look at this aspect again. Raising it twice before Home looks is the
    /// same as raising it once.
    pub fn show(&self, aspect: Aspect) {
        let (raise, _) = &self.shared.signals[aspect as usize];
        let _ = raise.try_send(());
    }

    /// Talks to the light until the program ends.
    pub fn run(&self, light: &impl Connection) -> ! {
        loop {
            self.do_next_job(light);
        }
    }

    fn do_next_job(&self, light: &impl Connection) {
        let news = match self.next_job() {
            Job::Identify => self.blink(light),
            Job::Write(change) => self.write(light, change),
            Job::Read(asked_at) => self.read(light, asked_at),
        };
        for aspect in news {
            self.show(aspect);
            self.log_news(aspect);
        }
    }

    fn log_news(&self, aspect: Aspect) {
        let level = match aspect {
            Aspect::Power | Aspect::Reachability => Level::Info,
            Aspect::Brightness | Aspect::Temperature => FADING,
        };
        log!(level, "{}: {}", self.shared.name, self.describe(aspect));
    }

    fn blink(&self, light: &impl Connection) -> News {
        if let Err(error) = light.identify() {
            warn!("{}: could not make it blink: {error}", self.shared.name);
        }
        News::new()
    }

    fn write(&self, light: &impl Connection, change: LightChange) -> News {
        let name = &self.shared.name;
        match light.write(change) {
            Ok(()) => {
                let level = change.power.map_or(FADING, |_| Level::Info);
                log!(level, "{name}: set to {change}");
                self.agreement().written()
            }
            Err(error) => {
                let known = self.reachability() == Reachability::Unreachable;
                let level = if known && change.power.is_none() {
                    FADING
                } else {
                    Level::Warn
                };
                log!(level, "{name}: could not set it to {change}: {error}");
                self.agreement().write_failed(Instant::now())
            }
        }
    }

    fn read(&self, light: &impl Connection, asked_at: Revision) -> News {
        match light.read() {
            Ok(state) => self.agreement().read(asked_at, state, Instant::now()),
            Err(error) => {
                debug!("{}: no answer: {error}", self.shared.name);
                self.agreement().read_failed(Instant::now())
            }
        }
    }

    fn next_job(&self) -> Job {
        let mut agreement = self.agreement();
        loop {
            match agreement.next_job(Instant::now()) {
                Next::Do(job) => return job,
                Next::Wait(duration) => {
                    let woken = self.shared.work.wait_timeout(agreement, duration);
                    agreement = woken.unwrap().0;
                }
            }
        }
    }

    fn describe(&self, aspect: Aspect) -> String {
        match (aspect, self.home()) {
            (Aspect::Power, Some(home)) => home.power.to_string(),
            (Aspect::Brightness, Some(home)) => home.brightness.to_string(),
            (Aspect::Temperature, Some(home)) => home.temperature.to_string(),
            _ => self.reachability().to_string(),
        }
    }

    fn agreement(&self) -> MutexGuard<'_, Agreement> {
        self.shared.agreement.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{Brightness, ColorTemperature, Power};
    use futures_lite::future::{block_on, poll_once};
    use std::cell::Cell;

    const READ_INTERVAL: Duration = Duration::from_millis(50);

    /// A light that is switched on until it gets told otherwise.
    struct FakeLight {
        state: Cell<LightState>,
        in_reach: Cell<bool>,
        blinks: Cell<u32>,
    }

    impl FakeLight {
        fn new() -> Self {
            Self {
                state: Cell::new(LightState {
                    power: Power::On,
                    brightness: Brightness::clamped(40),
                    temperature: ColorTemperature::clamped(200),
                }),
                in_reach: Cell::new(true),
                blinks: Cell::new(0),
            }
        }

        fn answer<T>(&self, answer: impl FnOnce() -> T) -> Result<T, &'static str> {
            if self.in_reach.get() {
                Ok(answer())
            } else {
                Err("out of reach")
            }
        }
    }

    impl Connection for FakeLight {
        type Error = &'static str;

        fn read(&self) -> Result<LightState, Self::Error> {
            self.answer(|| self.state.get())
        }

        fn write(&self, change: LightChange) -> Result<(), Self::Error> {
            self.answer(|| self.state.set(change.applied_to(self.state.get())))
        }

        fn identify(&self) -> Result<(), Self::Error> {
            self.answer(|| self.blinks.set(self.blinks.get() + 1))
        }
    }

    fn has_changed(sync: &LightSync, aspect: Aspect) -> bool {
        block_on(poll_once(sync.changed(aspect))).is_some()
    }

    #[test]
    fn home_hears_about_exactly_what_changed() {
        let light = FakeLight::new();
        let sync = LightSync::new("Desk", READ_INTERVAL);
        assert_eq!(sync.home(), None);

        sync.do_next_job(&light);
        assert_eq!(sync.home(), Some(light.state.get()));
        assert_eq!(sync.reachability(), Reachability::Reachable);
        assert_eq!(Aspect::ALL.map(|a| has_changed(&sync, a)), [true; 4]);
        assert_eq!(
            Aspect::ALL.map(|a| sync.describe(a)),
            ["on", "40 %", "200 mireds", "reachable"]
        );

        let mut changed = light.state.get();
        changed.brightness = Brightness::clamped(41);
        light.state.set(changed);
        sync.do_next_job(&light);

        assert_eq!(sync.home(), Some(changed));
        assert_eq!(
            Aspect::ALL.map(|a| has_changed(&sync, a)),
            [false, true, false, false]
        );
    }

    #[test]
    fn a_change_in_home_reaches_the_light_without_waiting_for_the_next_read() {
        let light = FakeLight::new();
        let sync = LightSync::new("Desk", Duration::from_secs(2));
        sync.do_next_job(&light);

        let home = sync.clone();
        let started = Instant::now();
        std::thread::spawn(move || {
            #[expect(
                clippy::disallowed_methods,
                reason = "fixed-wait: nothing shows that the other thread waits for work"
            )]
            std::thread::sleep(Duration::from_millis(50));
            home.change_from_home(Power::Off.into());
        });
        sync.do_next_job(&light);

        assert_eq!(light.state.get().power, Power::Off);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_blink_reaches_the_light_without_waiting_for_the_next_read() {
        let light = FakeLight::new();
        let sync = LightSync::new("Desk", Duration::from_secs(2));
        sync.do_next_job(&light);

        let home = sync.clone();
        std::thread::spawn(move || {
            #[expect(
                clippy::disallowed_methods,
                reason = "fixed-wait: nothing shows that the other thread waits for work"
            )]
            std::thread::sleep(Duration::from_millis(50));
            home.identify();
        });
        sync.do_next_job(&light);

        assert_eq!(light.blinks.get(), 1);
    }

    #[test]
    fn a_light_out_of_reach_is_reported_and_comes_back_with_its_own_state() {
        let light = FakeLight::new();
        let sync = LightSync::new("Desk", READ_INTERVAL);
        sync.do_next_job(&light);
        light.in_reach.set(false);

        sync.change_from_home(Power::Off.into());
        sync.do_next_job(&light);
        assert_eq!(sync.reachability(), Reachability::Reachable);
        sync.do_next_job(&light);
        assert_eq!(sync.reachability(), Reachability::Unreachable);
        assert_eq!(sync.describe(Aspect::Reachability), "does not answer");
        sync.do_next_job(&light);

        light.in_reach.set(true);
        sync.do_next_job(&light);

        assert_eq!(sync.reachability(), Reachability::Reachable);
        assert_eq!(sync.home(), Some(light.state.get()));
        assert_eq!(light.state.get().power, Power::On);
    }
}
