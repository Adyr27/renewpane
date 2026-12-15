use std::collections::VecDeque;

use renewpane_core::domain::settings::QualityTierOverride;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveQualityTier {
    Tier1Full,
    Tier2Frosted,
    Tier3MatteObsidian,
}

impl EffectiveQualityTier {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Tier1Full => 1,
            Self::Tier2Frosted => 2,
            Self::Tier3MatteObsidian => 3,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Tier1Full => "Tier 1 (Full Liquid Glass)",
            Self::Tier2Frosted => "Tier 2 (Light Frosted)",
            Self::Tier3MatteObsidian => "Tier 3 (Matte Obsidian)",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HardwareSignals {
    pub is_software_adapter: bool,
    pub is_rdp_session: bool,
    pub battery_saver_active: bool,
    pub reduced_transparency: bool,
    pub high_contrast: bool,
}

#[derive(Debug, Clone)]
pub struct QualityLadder {
    override_mode: QualityTierOverride,
    signals: HardwareSignals,
    frame_times_ms: VecDeque<f32>,
    auto_tier: EffectiveQualityTier,
}

impl QualityLadder {
    pub fn new(override_mode: QualityTierOverride, signals: HardwareSignals) -> Self {
        let mut ladder = Self {
            override_mode,
            signals,
            frame_times_ms: VecDeque::with_capacity(30),
            auto_tier: EffectiveQualityTier::Tier1Full,
        };
        ladder.recompute_initial_auto();
        ladder
    }

    #[allow(dead_code)]
    pub fn set_override(&mut self, mode: QualityTierOverride) {
        self.override_mode = mode;
        self.frame_times_ms.clear();
        self.recompute_initial_auto();
    }

    fn recompute_initial_auto(&mut self) {
        self.auto_tier = if self.signals.is_software_adapter
            || self.signals.is_rdp_session
            || self.signals.reduced_transparency
            || self.signals.high_contrast
        {
            EffectiveQualityTier::Tier3MatteObsidian
        } else if self.signals.battery_saver_active {
            EffectiveQualityTier::Tier2Frosted
        } else {
            EffectiveQualityTier::Tier1Full
        };
    }

    fn is_hardware_forced_tier3(&self) -> bool {
        self.signals.is_software_adapter
            || self.signals.is_rdp_session
            || self.signals.reduced_transparency
            || self.signals.high_contrast
    }

    pub fn record_frame_ms(&mut self, ms: f32) -> EffectiveQualityTier {
        if self.override_mode != QualityTierOverride::Auto {
            return self.effective_tier();
        }
        if self.frame_times_ms.len() == 30 {
            self.frame_times_ms.pop_front();
        }
        self.frame_times_ms.push_back(ms);

        if self.frame_times_ms.len() >= 30 {
            let mut sorted: Vec<f32> = self.frame_times_ms.iter().copied().collect();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let p95_idx = ((sorted.len() as f32) * 0.95).ceil() as usize;
            let p95 = sorted[p95_idx.min(sorted.len()).saturating_sub(1)];

            if self.auto_tier == EffectiveQualityTier::Tier1Full && p95 > 28.0 {
                self.auto_tier = EffectiveQualityTier::Tier2Frosted;
                self.frame_times_ms.clear();
            } else if self.auto_tier == EffectiveQualityTier::Tier2Frosted && p95 > 42.0 {
                self.auto_tier = EffectiveQualityTier::Tier3MatteObsidian;
                self.frame_times_ms.clear();
            } else if !self.is_hardware_forced_tier3() && p95 < 18.0 {
                if self.auto_tier == EffectiveQualityTier::Tier3MatteObsidian {
                    self.auto_tier = EffectiveQualityTier::Tier2Frosted;
                    self.frame_times_ms.clear();
                } else if self.auto_tier == EffectiveQualityTier::Tier2Frosted {
                    self.auto_tier = EffectiveQualityTier::Tier1Full;
                    self.frame_times_ms.clear();
                }
            }
        }
        self.effective_tier()
    }

    pub fn effective_tier(&self) -> EffectiveQualityTier {
        match self.override_mode {
            QualityTierOverride::Auto => self.auto_tier,
            QualityTierOverride::Tier1 => EffectiveQualityTier::Tier1Full,
            QualityTierOverride::Tier2 => EffectiveQualityTier::Tier2Frosted,
            QualityTierOverride::Tier3 => EffectiveQualityTier::Tier3MatteObsidian,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_or_rdp_immediately_selects_tier3() {
        let ladder = QualityLadder::new(
            QualityTierOverride::Auto,
            HardwareSignals {
                is_software_adapter: true,
                ..Default::default()
            },
        );
        assert_eq!(
            ladder.effective_tier(),
            EffectiveQualityTier::Tier3MatteObsidian
        );
    }

    #[test]
    fn vsync_60hz_stays_tier1() {
        let mut ladder = QualityLadder::new(QualityTierOverride::Auto, HardwareSignals::default());
        for _ in 0..60 {
            ladder.record_frame_ms(16.67);
        }
        assert_eq!(ladder.effective_tier(), EffectiveQualityTier::Tier1Full);
    }

    #[test]
    fn slow_frames_auto_downgrade_tier1_to_tier2_then_tier3_and_recover() {
        let mut ladder = QualityLadder::new(QualityTierOverride::Auto, HardwareSignals::default());
        assert_eq!(ladder.effective_tier(), EffectiveQualityTier::Tier1Full);

        for _ in 0..30 {
            ladder.record_frame_ms(32.0);
        }
        assert_eq!(ladder.effective_tier(), EffectiveQualityTier::Tier2Frosted);

        for _ in 0..30 {
            ladder.record_frame_ms(46.0);
        }
        assert_eq!(
            ladder.effective_tier(),
            EffectiveQualityTier::Tier3MatteObsidian
        );

        for _ in 0..30 {
            ladder.record_frame_ms(14.0);
        }
        assert_eq!(ladder.effective_tier(), EffectiveQualityTier::Tier2Frosted);

        for _ in 0..30 {
            ladder.record_frame_ms(14.0);
        }
        assert_eq!(ladder.effective_tier(), EffectiveQualityTier::Tier1Full);
    }

    #[test]
    fn manual_override_respects_user_choice() {
        let mut ladder = QualityLadder::new(QualityTierOverride::Tier1, HardwareSignals::default());
        for _ in 0..15 {
            ladder.record_frame_ms(40.0);
        }
        assert_eq!(ladder.effective_tier(), EffectiveQualityTier::Tier1Full);
    }
}
