use std::time::{Duration, Instant};

/// mpv owns the playback clock. Only throttle uploads when the source outruns the display.
#[derive(Default)]
pub(super) struct DisplayCadence {
    interval: Option<Duration>,
    next: Option<Instant>,
    pub waiting_until: Option<Instant>,
}

impl DisplayCadence {
    pub fn configure(&mut self, millihertz: Option<u32>, source_fps: Option<f64>) {
        let interval = millihertz.filter(|r| *r > 0).and_then(|r| {
            let hz = f64::from(r) / 1000.0;
            // Treat fractional rates such as 119.88 and 120 as matched clocks.
            source_fps
                .filter(|fps| fps.is_finite() && *fps > hz * 1.005)
                .map(|_| Duration::from_secs_f64(1.0 / hz))
        });
        if self.interval != interval {
            self.interval = interval;
            self.next = None;
            self.waiting_until = None;
        }
    }

    pub fn ready(&mut self, now: Instant) -> bool {
        self.waiting_until = self.next.filter(|deadline| now < *deadline);
        self.waiting_until.is_none()
    }

    pub fn consumed(&mut self, now: Instant) {
        self.next = self.interval.map(|period| {
            let next = self.next.unwrap_or(now) + period;
            if next > now { next } else { now + period }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_high_refresh_consumes_every_source_frame_and_screen_changes_repace_immediately() {
        let mut cadence = DisplayCadence::default();
        let start = Instant::now();
        for (refresh, fps) in [
            (Some(120000), 120.0),
            (Some(119880), 120.0),
            (Some(120000), 24.0),
            (None, 120.0),
        ] {
            cadence.configure(refresh, Some(fps));
            for i in 0..120 {
                let now = start + Duration::from_secs_f64(i as f64 / fps);
                assert!(cadence.ready(now));
                cadence.consumed(now);
            }
        }
        cadence.configure(Some(60000), Some(120.0));
        let accepted = (0..120)
            .filter(|i| {
                let now = start + Duration::from_secs_f64(*i as f64 / 120.0);
                if cadence.ready(now) {
                    cadence.consumed(now);
                    true
                } else {
                    false
                }
            })
            .count();
        assert!((59..=61).contains(&accepted), "{accepted}");
        cadence.configure(Some(120000), Some(120.0));
        assert!(cadence.ready(start));
    }
}
