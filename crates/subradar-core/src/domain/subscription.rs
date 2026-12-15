use serde::{Deserialize, Serialize};

use super::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId, ValidationError,
};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringCycleKind {
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomIntervalUnit {
    Days,
    Weeks,
    Months,
}

impl CustomIntervalUnit {
    pub const fn max_every(self) -> u16 {
        match self {
            Self::Days => 365,
            Self::Weeks => 52,
            Self::Months => 60,
        }
    }

    pub const fn label_singular(self) -> &'static str {
        match self {
            Self::Days => "day",
            Self::Weeks => "week",
            Self::Months => "month",
        }
    }

    pub const fn label_plural(self) -> &'static str {
        match self {
            Self::Days => "days",
            Self::Weeks => "weeks",
            Self::Months => "months",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BillingCycle {
    #[serde(rename_all = "camelCase")]
    Trial {
        duration_days: u16,
        trial_ends_on: IsoDate,
        post_trial_cycle: RecurringCycleKind,
        post_trial_amount_minor: MinorUnitAmount,
        /// Defaults to `true` for backwards compatibility with v1/v2 JSON rows & backups.
        #[serde(default = "default_true")]
        auto_renews: bool,
    },
    #[serde(rename_all = "camelCase")]
    Weekly { anchor_date: IsoDate },
    #[serde(rename_all = "camelCase")]
    Monthly {
        day_of_month: u8,
        anchor_date: IsoDate,
    },
    #[serde(rename_all = "camelCase")]
    Quarterly {
        day_of_month: u8,
        anchor_date: IsoDate,
    },
    #[serde(rename_all = "camelCase")]
    Yearly {
        month: u8,
        day_of_month: u8,
        anchor_date: IsoDate,
    },
    #[serde(rename_all = "camelCase")]
    CustomInterval {
        every: u16,
        unit: CustomIntervalUnit,
        anchor_date: IsoDate,
    },
}

impl BillingCycle {
    /// Trust-boundary validation called before SQLite upsert, backup import, and form save.
    pub fn validate(&self) -> Result<(), ValidationError> {
        match self {
            Self::Trial { duration_days, .. } => {
                if *duration_days == 0 || *duration_days > 3650 {
                    return Err(ValidationError::InvalidBillingInterval {
                        every: *duration_days,
                        reason: "trial duration_days must be between 1 and 3650",
                    });
                }
                Ok(())
            }
            Self::Monthly { day_of_month, .. } | Self::Quarterly { day_of_month, .. } => {
                if !(1..=31).contains(day_of_month) {
                    return Err(ValidationError::InvalidBillingInterval {
                        every: u16::from(*day_of_month),
                        reason: "day_of_month must be between 1 and 31",
                    });
                }
                Ok(())
            }
            Self::Yearly {
                month,
                day_of_month,
                ..
            } => {
                if !(1..=12).contains(month) || !(1..=31).contains(day_of_month) {
                    return Err(ValidationError::InvalidBillingInterval {
                        every: u16::from(*month),
                        reason: "yearly month must be 1..=12 and day_of_month 1..=31",
                    });
                }
                Ok(())
            }
            Self::CustomInterval { every, unit, .. } => {
                if *every == 0 || *every > unit.max_every() {
                    return Err(ValidationError::InvalidBillingInterval {
                        every: *every,
                        reason: "custom interval out of allowed range",
                    });
                }
                Ok(())
            }
            Self::Weekly { .. } => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SubscriptionStatus {
    Active,
    #[serde(rename_all = "camelCase")]
    CancelQueued {
        queued_at: IsoTimestamp,
    },
    #[serde(rename_all = "camelCase")]
    Cancelled {
        cancelled_at: IsoTimestamp,
    },
    #[serde(rename_all = "camelCase")]
    Paused {
        paused_at: IsoTimestamp,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceCategory {
    Streaming,
    Music,
    Ai,
    Productivity,
    Cloud,
    Telecom,
    Gaming,
    Fitness,
    News,
    Shopping,
    Housing,
    Utilities,
    Family,
    Insurance,
    Transport,
    #[serde(other)]
    Other,
}

impl ServiceCategory {
    pub const ALL: [Self; 16] = [
        Self::Streaming,
        Self::Music,
        Self::Ai,
        Self::Productivity,
        Self::Cloud,
        Self::Telecom,
        Self::Gaming,
        Self::Fitness,
        Self::News,
        Self::Shopping,
        Self::Housing,
        Self::Utilities,
        Self::Family,
        Self::Insurance,
        Self::Transport,
        Self::Other,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Streaming => "streaming",
            Self::Music => "music",
            Self::Ai => "ai",
            Self::Productivity => "productivity",
            Self::Cloud => "cloud",
            Self::Telecom => "telecom",
            Self::Gaming => "gaming",
            Self::Fitness => "fitness",
            Self::News => "news",
            Self::Shopping => "shopping",
            Self::Housing => "housing",
            Self::Utilities => "utilities",
            Self::Family => "family",
            Self::Insurance => "insurance",
            Self::Transport => "transport",
            Self::Other => "other",
        }
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Streaming => "Streaming",
            Self::Music => "Music",
            Self::Ai => "AI",
            Self::Productivity => "Work & Apps",
            Self::Cloud => "Cloud Storage",
            Self::Telecom => "Phone & Internet",
            Self::Gaming => "Gaming",
            Self::Fitness => "Gym & Health",
            Self::News => "News & Reading",
            Self::Shopping => "Shopping",
            Self::Housing => "Rent & Housing",
            Self::Utilities => "Bills & Utilities",
            Self::Family => "Family",
            Self::Insurance => "Insurance",
            Self::Transport => "Transport",
            Self::Other => "Other",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "streaming" => Some(Self::Streaming),
            "music" => Some(Self::Music),
            "ai" => Some(Self::Ai),
            "productivity" => Some(Self::Productivity),
            "cloud" => Some(Self::Cloud),
            "telecom" => Some(Self::Telecom),
            "gaming" => Some(Self::Gaming),
            "fitness" => Some(Self::Fitness),
            "news" => Some(Self::News),
            "shopping" => Some(Self::Shopping),
            "housing" => Some(Self::Housing),
            "utilities" => Some(Self::Utilities),
            "family" => Some(Self::Family),
            "insurance" => Some(Self::Insurance),
            "transport" => Some(Self::Transport),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn parse_or_other(raw: &str) -> Self {
        Self::parse(raw).unwrap_or(Self::Other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub id: SubscriptionId,
    pub name: String,
    pub service_slug: Option<ServiceSlug>,
    pub category: ServiceCategory,
    pub amount_minor: MinorUnitAmount,
    pub currency_code: IsoCurrencyCode,
    pub cycle: BillingCycle,
    pub status: SubscriptionStatus,
    pub cancel_url: Option<SafeHttpUrl>,
    pub cancel_steps_hint: Option<String>,
    pub notes: String,
    pub brand_color: HexColor,
    pub created_at: IsoTimestamp,
    pub updated_at: IsoTimestamp,
    pub deleted_at: Option<IsoTimestamp>,
}
