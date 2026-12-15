use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub struct Spring1D {
    pub k: f32,
    pub c: f32,
    pub m: f32,
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub reduced_motion: bool,
}

impl Spring1D {
    pub fn from_damping_response(
        damping_ratio: f32,
        response_sec: f32,
        initial: f32,
        reduced_motion: bool,
    ) -> Self {
        let safe_response = response_sec.max(0.05);
        let omega = TAU / safe_response;
        let k = omega * omega;
        let c = 2.0 * damping_ratio.max(0.1) * omega;
        Self {
            k,
            c,
            m: 1.0,
            value: initial,
            velocity: 0.0,
            target: initial,
            reduced_motion,
        }
    }

    pub fn pill_morph(initial: f32, reduced_motion: bool) -> Self {
        Self::from_damping_response(1.0, 0.30, initial, reduced_motion)
    }

    pub fn cursor_smooth(initial: f32, reduced_motion: bool) -> Self {
        Self::from_damping_response(1.0, 0.22, initial, reduced_motion)
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
        if self.reduced_motion {
            self.value = target;
            self.velocity = 0.0;
        }
    }

    /// 0ms keyboard-action gate (Emil Kowalski rule).
    pub fn snap_immediate(&mut self, target: f32) {
        self.target = target;
        self.value = target;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.001 && self.velocity.abs() < 0.001
    }

    pub fn step(&mut self, dt_sec: f32) -> f32 {
        if self.reduced_motion {
            self.value = self.target;
            self.velocity = 0.0;
            return self.value;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return self.value;
        }
        let dt = dt_sec.clamp(0.0001, 0.0333);
        let force = -self.k * (self.value - self.target) - self.c * self.velocity;
        let accel = force / self.m;
        self.velocity += accel * dt;
        self.value += self.velocity * dt;

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_and_settles_without_reduced_motion() {
        let mut s = Spring1D::pill_morph(0.0, false);
        s.set_target(1.0);
        for _ in 0..120 {
            s.step(1.0 / 60.0);
        }
        assert!(s.is_settled());
        assert!((s.value - 1.0).abs() < 0.002);
    }

    #[test]
    fn reduced_motion_and_snap_immediate_are_instant() {
        let mut s = Spring1D::from_damping_response(1.0, 0.26, 0.0, true);
        s.set_target(1.0);
        assert_eq!(s.value, 1.0);
        assert!(s.is_settled());

        let mut s2 = Spring1D::from_damping_response(0.80, 0.28, 0.0, false);
        s2.snap_immediate(1.0);
        assert_eq!(s2.value, 1.0);
        assert_eq!(s2.velocity, 0.0);
    }
}
