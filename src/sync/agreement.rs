//! Decides what to do next so that Home and the light end up showing the same state.
//!
//! This is the whole decision logic, without threads, sockets or a clock of its own.

use std::fmt;
use std::time::{Duration, Instant};

use crate::light::{LightChange, LightState};

/// A command from Home often arrives as several changes in a row. They are collected
/// for this long, so that the light gets them as one request.
const GATHER: Duration = Duration::from_millis(20);
const RETRY_DELAY: Duration = Duration::from_millis(200);
/// A light counts as unreachable after this many failed requests in a row.
const FAILURES_UNTIL_UNREACHABLE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reachability {
    Reachable,
    Unreachable,
}

impl fmt::Display for Reachability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reachable => "reachable",
            Self::Unreachable => "does not answer",
        })
    }
}

/// Part of what Home shows about a light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    Power,
    Brightness,
    Temperature,
    Reachability,
}

impl Aspect {
    pub const ALL: [Self; 4] = [
        Self::Power,
        Self::Brightness,
        Self::Temperature,
        Self::Reachability,
    ];
}

/// What Home has to learn, because it currently shows something else.
pub type News = Vec<Aspect>;

/// What follows from a request that failed.
pub struct Failure {
    pub news: News,
    /// What Home changed while the request was under way, if the light won't get it anymore.
    /// The bridge never tried to send it, so nothing else tells that it is lost.
    pub dropped: Option<LightChange>,
}

/// Marks a point in the sequence of changes made in Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision(u64);

/// The next request to send to the light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Identify,
    Write(LightChange),
    Read(Revision),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Do(Job),
    Wait(Duration),
}

pub struct Agreement {
    /// What Home shows. Unknown until the light has answered once.
    home: Option<LightState>,
    reachability: Reachability,
    revision: Revision,
    /// The changes made in Home that the light doesn't have yet, and when to send them.
    wanted: LightChange,
    write_at: Option<Instant>,
    /// The changes sent last. They are wanted again if the light doesn't get them.
    sent: LightChange,
    read_at: Instant,
    read_interval: Duration,
    identify: bool,
    failures: u32,
}

impl Agreement {
    pub fn new(now: Instant, read_interval: Duration) -> Self {
        Self {
            home: None,
            reachability: Reachability::Unreachable,
            revision: Revision(0),
            wanted: LightChange::default(),
            write_at: None,
            sent: LightChange::default(),
            read_at: now,
            read_interval,
            identify: false,
            failures: 0,
        }
    }

    pub fn home(&self) -> Option<LightState> {
        self.home
    }

    pub fn reachability(&self) -> Reachability {
        self.reachability
    }

    /// Home changed something. Before the light has answered for the first time there is
    /// nothing to change, and Home learns the light's state when it does. Returns the change
    /// if it is dropped for that reason.
    ///
    /// While a color or the brightness fades, the same value arrives again and again, so
    /// those repetitions are left out.
    pub fn change_from_home(&mut self, change: LightChange, now: Instant) -> Option<LightChange> {
        let Some(home) = &mut self.home else {
            return Some(change);
        };
        let before = std::mem::replace(home, change.applied_to(*home));
        if *home == before && change.power.is_none() {
            return None;
        }
        self.wanted = self.wanted.followed_by(change);
        self.revision.0 += 1;
        self.write_at.get_or_insert(now + GATHER);
        None
    }

    pub fn identify(&mut self) {
        self.identify = true;
    }

    pub fn next_job(&mut self, now: Instant) -> Next {
        if self.identify {
            self.identify = false;
            return Next::Do(Job::Identify);
        }
        if let Some(write_at) = self.write_at {
            if now < write_at {
                return Next::Wait(write_at - now);
            }
            self.write_at = None;
            self.sent = std::mem::take(&mut self.wanted);
            return Next::Do(Job::Write(self.sent));
        }
        if let Some(wait) = self.read_at.checked_duration_since(now)
            && !wait.is_zero()
        {
            return Next::Wait(wait);
        }
        Next::Do(Job::Read(self.revision))
    }

    pub fn written(&mut self) -> News {
        self.answered()
    }

    /// The light gets one more chance. After that it is unreachable and the change is
    /// dropped: a light that comes back hours later must not jump to an old wish.
    pub fn write_failed(&mut self, now: Instant) -> Failure {
        let unsent = self.wanted;
        self.wanted = self.sent.followed_by(unsent);
        self.write_at.get_or_insert(now + RETRY_DELAY);
        self.failed(unsent, now)
    }

    /// The light's own state wins over what Home shows, unless Home changed something
    /// while the light was answering.
    pub fn read(&mut self, asked_at: Revision, light: LightState, now: Instant) -> News {
        self.read_at = now + self.read_interval;
        let mut news = self.answered();
        if asked_at != self.revision {
            return news;
        }
        let Some(home) = self.home.replace(light) else {
            return Aspect::ALL.into();
        };
        if home.power != light.power {
            news.push(Aspect::Power);
        }
        if home.brightness != light.brightness {
            news.push(Aspect::Brightness);
        }
        if home.temperature != light.temperature {
            news.push(Aspect::Temperature);
        }
        news
    }

    pub fn read_failed(&mut self, now: Instant) -> Failure {
        self.failed(self.wanted, now)
    }

    fn answered(&mut self) -> News {
        self.failures = 0;
        if self.reachability == Reachability::Reachable {
            return News::new();
        }
        self.reachability = Reachability::Reachable;
        vec![Aspect::Reachability]
    }

    fn failed(&mut self, unsent: LightChange, now: Instant) -> Failure {
        self.read_at = now + self.read_interval;
        self.failures += 1;
        if self.failures < FAILURES_UNTIL_UNREACHABLE {
            return Failure {
                news: News::new(),
                dropped: None,
            };
        }
        self.wanted = LightChange::default();
        self.write_at = None;
        self.reachability = Reachability::Unreachable;
        let news = if self.failures == FAILURES_UNTIL_UNREACHABLE {
            vec![Aspect::Reachability]
        } else {
            News::new()
        };
        let dropped = (unsent != LightChange::default()).then_some(unsent);
        Failure { news, dropped }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{Brightness, ColorTemperature, Power, any_state};
    use proptest::prelude::*;

    const READ_INTERVAL: Duration = Duration::from_secs(3);

    fn state(power: Power, percent: i64, mireds: i64) -> LightState {
        LightState {
            power,
            brightness: Brightness::clamped(percent),
            temperature: ColorTemperature::clamped(mireds),
        }
    }

    fn off() -> LightChange {
        Power::Off.into()
    }

    fn brightness(percent: i64) -> LightChange {
        Brightness::clamped(percent).into()
    }

    fn temperature(mireds: i64) -> LightChange {
        ColorTemperature::clamped(mireds).into()
    }

    /// An agreement whose light has just answered with the given state.
    fn agreed_on(light: LightState, now: Instant) -> Agreement {
        let mut agreement = Agreement::new(now, READ_INTERVAL);
        let Next::Do(Job::Read(revision)) = agreement.next_job(now) else {
            panic!("a new agreement starts with a read");
        };
        agreement.read(revision, light, now);
        agreement
    }

    #[test]
    fn home_learns_everything_from_the_first_answer() {
        let now = Instant::now();
        let light = state(Power::On, 40, 200);
        let mut agreement = Agreement::new(now, READ_INTERVAL);
        assert_eq!(agreement.home(), None);
        assert_eq!(agreement.reachability(), Reachability::Unreachable);

        assert_eq!(agreement.next_job(now), Next::Do(Job::Read(Revision(0))));
        assert_eq!(agreement.read(Revision(0), light, now), Aspect::ALL);

        assert_eq!(agreement.home(), Some(light));
        assert_eq!(agreement.reachability(), Reachability::Reachable);
        assert_eq!(agreement.next_job(now), Next::Wait(READ_INTERVAL));
        assert_eq!(
            agreement.next_job(now + READ_INTERVAL),
            Next::Do(Job::Read(Revision(0)))
        );
    }

    #[test]
    fn changes_before_the_first_answer_have_no_effect() {
        let now = Instant::now();
        let mut agreement = Agreement::new(now, READ_INTERVAL);

        agreement.change_from_home(off(), now);

        assert_eq!(agreement.home(), None);
        assert_eq!(
            agreement.next_job(now + GATHER),
            Next::Do(Job::Read(Revision(0)))
        );
    }

    #[test]
    fn changes_that_arrive_together_become_one_write() {
        let now = Instant::now();
        let mut agreement = agreed_on(state(Power::On, 40, 200), now);

        agreement.change_from_home(brightness(80), now);
        assert_eq!(agreement.next_job(now), Next::Wait(GATHER));
        agreement.change_from_home(temperature(300), now + GATHER / 2);
        agreement.change_from_home(off(), now + GATHER / 2);

        assert_eq!(
            agreement.next_job(now + GATHER),
            Next::Do(Job::Write(LightChange {
                power: Some(Power::Off),
                brightness: Some(Brightness::clamped(80)),
                temperature: Some(ColorTemperature::clamped(300)),
            }))
        );
        assert_eq!(agreement.written(), []);
        assert_eq!(
            agreement.next_job(now + GATHER),
            Next::Wait(READ_INTERVAL - GATHER)
        );
    }

    #[test]
    fn repeated_values_are_sent_only_for_the_power() {
        let now = Instant::now();
        let mut agreement = agreed_on(state(Power::On, 40, 200), now);

        agreement.change_from_home(brightness(40), now);
        agreement.change_from_home(temperature(200), now);
        assert_eq!(agreement.next_job(now), Next::Wait(READ_INTERVAL));

        agreement.change_from_home(Power::On.into(), now);
        assert_eq!(
            agreement.next_job(now + GATHER),
            Next::Do(Job::Write(Power::On.into()))
        );
    }

    #[test]
    fn a_change_in_home_leaves_the_rest_of_the_light_alone() {
        let mut world = World::new(state(Power::On, 40, 200), state(Power::On, 40, 200));
        world.pass(GATHER);
        world.happens(Event::OutsideChange(state(Power::Off, 40, 200)));

        world.happens(Event::HomeChange(temperature(300)));
        world.pass(READ_INTERVAL);

        assert_eq!(world.light, state(Power::Off, 40, 300));
        assert_eq!(world.shown, world.light);
    }

    #[test]
    fn home_learns_only_what_changed_outside_home() {
        let now = Instant::now();
        let before = state(Power::On, 40, 200);
        let news = |light| agreed_on(before, now).read(Revision(0), light, now);

        assert_eq!(news(before), []);
        assert_eq!(news(state(Power::Off, 40, 200)), [Aspect::Power]);
        assert_eq!(news(state(Power::On, 41, 200)), [Aspect::Brightness]);
        assert_eq!(news(state(Power::On, 40, 201)), [Aspect::Temperature]);
    }

    #[test]
    fn an_answer_older_than_a_change_in_home_is_ignored() {
        let now = Instant::now();
        let mut agreement = agreed_on(state(Power::On, 40, 200), now);
        let later = now + READ_INTERVAL;
        let Next::Do(Job::Read(asked_at)) = agreement.next_job(later) else {
            panic!("a read is due");
        };

        agreement.change_from_home(off(), later);
        let news = agreement.read(asked_at, state(Power::On, 40, 200), later);

        assert_eq!(news, []);
        assert_eq!(
            agreement.next_job(later + GATHER),
            Next::Do(Job::Write(off()))
        );
    }

    #[test]
    fn a_failed_write_is_retried_once_and_then_dropped() {
        let now = Instant::now();
        let light = state(Power::On, 40, 200);
        let mut agreement = agreed_on(light, now);
        agreement.change_from_home(off(), now);
        let first = now + GATHER;
        assert_eq!(agreement.next_job(first), Next::Do(Job::Write(off())));

        assert_eq!(agreement.write_failed(first).news, []);
        assert_eq!(agreement.reachability(), Reachability::Reachable);
        assert_eq!(agreement.next_job(first), Next::Wait(RETRY_DELAY));
        let second = first + RETRY_DELAY;
        assert_eq!(agreement.next_job(second), Next::Do(Job::Write(off())));

        let unreachable = [Aspect::Reachability];
        assert_eq!(agreement.write_failed(second).news, unreachable);
        assert_eq!(agreement.reachability(), Reachability::Unreachable);
        assert_eq!(agreement.next_job(second), Next::Wait(READ_INTERVAL));

        let back = second + READ_INTERVAL;
        let Next::Do(Job::Read(asked_at)) = agreement.next_job(back) else {
            panic!("a read is due");
        };
        assert_eq!(
            agreement.read(asked_at, light, back),
            [Aspect::Reachability, Aspect::Power]
        );
        assert_eq!(agreement.home(), Some(light));
    }

    #[test]
    fn a_write_that_works_ends_a_series_of_failures() {
        let now = Instant::now();
        let mut agreement = agreed_on(state(Power::On, 40, 200), now);
        agreement.change_from_home(off(), now);
        agreement.next_job(now + GATHER);
        agreement.write_failed(now);

        agreement.written();

        assert_eq!(agreement.read_failed(now).news, []);
        assert_eq!(agreement.reachability(), Reachability::Reachable);
    }

    #[test]
    fn a_newer_change_replaces_a_failed_one() {
        let now = Instant::now();
        let mut agreement = agreed_on(state(Power::On, 40, 200), now);
        agreement.change_from_home(brightness(50), now);
        agreement.next_job(now + GATHER);
        agreement.change_from_home(brightness(60), now + GATHER);

        agreement.write_failed(now + GATHER);

        assert_eq!(
            agreement.next_job(now + GATHER * 2),
            Next::Do(Job::Write(brightness(60)))
        );
    }

    #[test]
    fn single_failed_reads_do_not_make_a_light_unreachable() {
        let now = Instant::now();
        let light = state(Power::On, 40, 200);
        let mut agreement = agreed_on(light, now);

        for _ in 0..3 {
            assert_eq!(agreement.read_failed(now).news, []);
            assert_eq!(agreement.next_job(now), Next::Wait(READ_INTERVAL));
            assert_eq!(agreement.read(Revision(0), light, now), []);
        }
        assert_eq!(agreement.read_failed(now).news, []);
        assert_eq!(agreement.read_failed(now).news, [Aspect::Reachability]);
        assert_eq!(agreement.reachability(), Reachability::Unreachable);
        assert_eq!(agreement.read_failed(now).news, [], "Home already knows");
    }

    #[test]
    fn blinking_comes_first_and_happens_once() {
        let now = Instant::now();
        let mut agreement = Agreement::new(now, READ_INTERVAL);

        agreement.identify();

        assert_eq!(agreement.next_job(now), Next::Do(Job::Identify));
        assert_eq!(agreement.next_job(now), Next::Do(Job::Read(Revision(0))));
    }

    /// Something that happens around the bridge.
    #[derive(Clone, Debug)]
    enum Event {
        HomeChange(LightChange),
        /// Someone uses the button on the light or the Elgato app.
        OutsideChange(LightState),
        /// The light goes out of reach or comes back.
        Reach(bool),
        Time(Duration),
    }

    fn any_change() -> impl Strategy<Value = LightChange> {
        (any_state(), 0..3).prop_map(|(state, part)| match part {
            0 => state.power.into(),
            1 => state.brightness.into(),
            _ => state.temperature.into(),
        })
    }

    fn any_event() -> impl Strategy<Value = Event> {
        prop_oneof![
            4 => any_change().prop_map(Event::HomeChange),
            1 => any_state().prop_map(Event::OutsideChange),
            1 => any::<bool>().prop_map(Event::Reach),
            4 => (0..4000u64).prop_map(|ms| Event::Time(Duration::from_millis(ms))),
        ]
    }

    /// The light, Home and the bridge between them.
    struct World {
        now: Instant,
        agreement: Agreement,
        light: LightState,
        in_reach: bool,
        /// What Home shows, kept up to date only through the news the bridge sends.
        shown: LightState,
        shown_reachability: Reachability,
        steps: usize,
    }

    impl World {
        fn new(light: LightState, shown: LightState) -> Self {
            let now = Instant::now();
            Self {
                now,
                agreement: Agreement::new(now, READ_INTERVAL),
                light,
                in_reach: true,
                shown,
                shown_reachability: Reachability::Unreachable,
                steps: 0,
            }
        }

        fn happens(&mut self, event: Event) {
            match event {
                Event::HomeChange(change) => {
                    self.shown = change.applied_to(self.shown);
                    self.agreement.change_from_home(change, self.now);
                }
                Event::OutsideChange(state) => self.light = state,
                Event::Reach(in_reach) => self.in_reach = in_reach,
                Event::Time(duration) => self.pass(duration),
            }
        }

        fn pass(&mut self, duration: Duration) {
            let end = self.now + duration;
            while self.now < end {
                self.steps += 1;
                assert!(self.steps < 10_000, "the bridge keeps the light busy");
                let news = match self.agreement.next_job(self.now) {
                    Next::Wait(wait) => {
                        self.now = end.min(self.now + wait);
                        continue;
                    }
                    Next::Do(Job::Identify) => continue,
                    Next::Do(Job::Write(change)) if self.in_reach => {
                        self.light = change.applied_to(self.light);
                        self.agreement.written()
                    }
                    Next::Do(Job::Write(_)) => self.agreement.write_failed(self.now).news,
                    Next::Do(Job::Read(revision)) if self.in_reach => {
                        self.agreement.read(revision, self.light, self.now)
                    }
                    Next::Do(Job::Read(_)) => self.agreement.read_failed(self.now).news,
                };
                self.tell_home(news);
            }
        }

        fn tell_home(&mut self, news: News) {
            for aspect in news {
                if aspect == Aspect::Reachability {
                    self.shown_reachability = self.agreement.reachability();
                    continue;
                }
                let home = self.agreement.home().expect("news about a known state");
                match aspect {
                    Aspect::Power => self.shown.power = home.power,
                    Aspect::Brightness => self.shown.brightness = home.brightness,
                    _ => self.shown.temperature = home.temperature,
                }
            }
        }
    }

    proptest! {
        #[test]
        fn home_and_light_always_end_up_the_same(
            light in any_state(),
            shown in any_state(),
            events in prop::collection::vec(any_event(), 0..40),
        ) {
            let mut world = World::new(light, shown);
            for event in events {
                world.happens(event);
            }

            world.happens(Event::Reach(true));
            world.pass(READ_INTERVAL * 2);

            prop_assert_eq!(world.shown, world.light);
            prop_assert_eq!(world.shown_reachability, Reachability::Reachable);
        }

        #[test]
        fn a_reachable_light_does_what_home_asked_last(
            light in any_state(),
            changes in prop::collection::vec((any_change(), 0..60u64), 1..20),
        ) {
            let mut world = World::new(light, light);
            world.pass(Duration::from_millis(1));
            let mut wanted = light;
            for (change, pause) in changes {
                world.happens(Event::HomeChange(change));
                world.pass(Duration::from_millis(pause));
                wanted = world.shown;
            }

            world.pass(GATHER * 2);

            prop_assert_eq!(world.light, wanted);
            prop_assert_eq!(world.shown, wanted);
        }

        #[test]
        fn home_sees_that_a_light_is_out_of_reach(
            light in any_state(),
            events in prop::collection::vec(any_event(), 0..20),
        ) {
            let mut world = World::new(light, light);
            for event in events {
                world.happens(event);
            }

            world.happens(Event::Reach(false));
            world.pass(READ_INTERVAL * 3);

            prop_assert_eq!(world.shown_reachability, Reachability::Unreachable);
        }
    }
}
