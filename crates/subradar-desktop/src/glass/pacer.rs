use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacerState {
    Active,
    Settling { quiet_since: Instant },
    IdleSleep,
}

#[derive(Debug, Clone)]
pub struct FramePacer {
    state: PacerState,
    cooldown: Duration,
    last_tick: Instant,
}

impl FramePacer {
    pub fn new(now: Instant) -> Self {
        Self {
            state: PacerState::Active,
            cooldown: Duration::from_millis(250),
            last_tick: now,
        }
    }

    pub fn state(&self) -> PacerState {
        self.state
    }

    pub fn wake(&mut self, now: Instant) {
        self.state = PacerState::Active;
        self.last_tick = now;
    }

    pub fn tick(&mut self, now: Instant, any_spring_active: bool, interaction_active: bool) -> f32 {
        let dt = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        self.last_tick = now;

        if any_spring_active || interaction_active {
            self.state = PacerState::Active;
            return dt;
        }

        match self.state {
            PacerState::Active => {
                self.state = PacerState::Settling { quiet_since: now };
            }
            PacerState::Settling { quiet_since } => {
                if now.saturating_duration_since(quiet_since) >= self.cooldown {
                    self.state = PacerState::IdleSleep;
                }
            }
            PacerState::IdleSleep => {}
        }

        dt
    }

    pub fn needs_frame_subscription(&self) -> bool {
        !matches!(self.state, PacerState::IdleSleep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_pacer_transitions_active_to_settling_to_idle_sleep() {
        let t0 = Instant::now();
        let mut pacer = FramePacer::new(t0);
        assert_eq!(pacer.state(), PacerState::Active);
        assert!(pacer.needs_frame_subscription());

        pacer.tick(t0 + Duration::from_millis(16), false, false);
        assert!(matches!(pacer.state(), PacerState::Settling { .. }));

        pacer.tick(t0 + Duration::from_millis(270), false, false);
        assert_eq!(pacer.state(), PacerState::IdleSleep);
        assert!(!pacer.needs_frame_subscription());

        pacer.wake(t0 + Duration::from_millis(500));
        assert_eq!(pacer.state(), PacerState::Active);
        assert!(pacer.needs_frame_subscription());
    }
}
