//! When to preview the text of a model that can't stream. A preview decodes the
//! audio since the last cut from scratch, so it costs compute every time.

use std::time::{Duration, Instant};

use log::info;

/// The shortest time between two previews.
const MIN_INTERVAL: Duration = Duration::from_millis(400);
/// The engine rests this many times as long as a preview took, so on any machine
/// previews keep it busy for about a fifth of the time.
const REST_FACTOR: u32 = 4;
/// Stopping a recording waits for the preview being decoded. A machine that
/// takes longer than this for one is too slow to preview the recording further.
const MAX_TOOK: Duration = Duration::from_secs(2);
/// From less audio than this, about a second of speech after the silence a
/// recording keeps before it, models guess: often in another language.
const MIN_SAMPLES: usize = 16_000 * 7 / 5;

pub(super) struct PreviewClock {
    next: Instant,
    /// How much of the recording the last preview covered.
    covered: usize,
    runs: u32,
    took: Duration,
    longest: Duration,
}

impl PreviewClock {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            next: now,
            covered: 0,
            runs: 0,
            took: Duration::ZERO,
            longest: Duration::ZERO,
        }
    }

    /// How long until the next preview is due, zero when it is due now; `None`
    /// until there is audio to add. `recorded` is the whole recording so far
    /// and `pending` the part of it a preview would decode.
    pub(super) fn due_in(&self, now: Instant, recorded: usize, pending: usize) -> Option<Duration> {
        (recorded > self.covered && pending >= MIN_SAMPLES)
            .then(|| self.next.saturating_duration_since(now))
    }

    /// A preview of the first `recorded` samples ran from `started` to `ended`.
    pub(super) fn ran(&mut self, started: Instant, ended: Instant, recorded: usize) {
        let took = ended.saturating_duration_since(started);
        self.next = (started + MIN_INTERVAL).max(ended + took * REST_FACTOR);
        self.covered = recorded;
        self.runs += 1;
        self.took += took;
        self.longest = self.longest.max(took);
    }

    /// Whether every preview so far was fast enough to go on with more.
    pub(super) fn keeps_up(&self) -> bool {
        self.longest <= MAX_TOOK
    }

    /// Logs what the previews of a recording cost.
    pub(super) fn log(&self, recorded: usize) {
        info!(
            "{} live previews took {:.2}s (longest {:.2}s) during {:.1}s of audio",
            self.runs,
            self.took.as_secs_f64(),
            self.longest.as_secs_f64(),
            recorded as f64 / 16_000.0
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 16_000;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Runs a preview that takes `took` as soon as one is due after `now`, with
    /// new audio always there. When it started and ended.
    fn run_next(clock: &mut PreviewClock, now: Instant, took: Duration) -> (Instant, Instant) {
        let recorded = clock.covered + SECOND;
        let wait = clock.due_in(now, recorded, 2 * SECOND).unwrap();
        let started = now + wait;
        clock.ran(started, started + took, recorded);
        (started, started + took)
    }

    #[test]
    fn waits_for_enough_audio() {
        let now = Instant::now();
        let clock = PreviewClock::new(now);
        assert_eq!(clock.due_in(now, 0, 0), None);
        assert_eq!(clock.due_in(now, MIN_SAMPLES - 1, MIN_SAMPLES - 1), None);
        assert_eq!(
            clock.due_in(now, MIN_SAMPLES, MIN_SAMPLES),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn nothing_is_due_without_new_audio() {
        let now = Instant::now();
        let mut clock = PreviewClock::new(now);
        clock.ran(now, now + ms(50), 2 * SECOND);
        assert_eq!(clock.due_in(now + ms(5000), 2 * SECOND, 2 * SECOND), None);
    }

    #[test]
    fn a_fast_model_previews_at_the_minimum_interval() {
        let now = Instant::now();
        let mut clock = PreviewClock::new(now);
        let (first, ended) = run_next(&mut clock, now, ms(50));
        let (second, _) = run_next(&mut clock, ended, ms(50));
        assert_eq!(second - first, MIN_INTERVAL);
    }

    #[test]
    fn a_slow_preview_is_the_last() {
        let now = Instant::now();
        let mut clock = PreviewClock::new(now);
        let (_, ended) = run_next(&mut clock, now, MAX_TOOK);
        assert!(clock.keeps_up());
        run_next(&mut clock, ended, MAX_TOOK + ms(1));
        assert!(!clock.keeps_up());
    }

    /// The more audio a preview decodes, the longer it takes; the rest grows
    /// with it, from the first one on.
    #[test]
    fn previews_take_a_fifth_of_the_time_at_most() {
        let start = Instant::now();
        let mut clock = PreviewClock::new(start);
        let mut now = start;
        for took in [700, 1500, 4000, 9000] {
            (_, now) = run_next(&mut clock, now, ms(took));
        }
        let (next, _) = run_next(&mut clock, now, ms(0));
        assert_eq!(next - start, 5 * clock.took);
    }
}
