use serde::{Deserialize, Serialize};

use super::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringCycleKind {
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    Other,
}

impl ServiceCategory {
    pub fn as_str(self) -> &'static str {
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
            Self::Other => "other",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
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
            "other" => Some(Self::Other),
            _ => None,
        }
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
