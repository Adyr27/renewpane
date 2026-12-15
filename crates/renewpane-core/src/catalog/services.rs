use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::ids::{HexColor, IsoCurrencyCode, MinorUnitAmount, SafeHttpUrl, ServiceSlug};
use crate::domain::subscription::{RecurringCycleKind, ServiceCategory};
use crate::fx::convert::{convert_minor_amount, FxRateSnapshot};

pub const CATALOG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CATALOG_JSON_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CATALOG_SERVICES: usize = 500;
pub const MAX_PLANS_PER_SERVICE: usize = 24;
pub const REMOTE_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Adyr27/renewpane/main/crates/renewpane-core/src/catalog/catalog.json";

const EMBEDDED_CATALOG_JSON: &str = include_str!("catalog.json");

fn default_true() -> bool {
    true
}
fn default_global_region() -> ServiceRegion {
    ServiceRegion::Global
}
fn default_other_category() -> ServiceCategory {
    ServiceCategory::Other
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceRegion {
    Global,
    Ph,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPlan {
    pub id: String,
    pub label: String,
    pub cycle: RecurringCycleKind,
    pub default_currency: String,
    pub default_price_minor: i64,
    #[serde(default)]
    pub regional_prices: HashMap<String, i64>,
    #[serde(default)]
    pub trial_days: Option<u16>,
    #[serde(default = "default_true")]
    pub trial_auto_renews: bool,
    #[serde(default)]
    pub popular: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceResolutionSource {
    LocalRegional,
    ConvertedFromFx {
        base_currency: IsoCurrencyCode,
        base_minor: MinorUnitAmount,
    },
    DefaultFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedPlanPrice {
    pub amount_minor: MinorUnitAmount,
    pub currency: IsoCurrencyCode,
    pub source: PriceResolutionSource,
}

impl CatalogPlan {
    pub fn resolve_price(
        &self,
        home_currency: IsoCurrencyCode,
        fx: &FxRateSnapshot,
    ) -> ResolvedPlanPrice {
        // 1. Direct local regional price hit
        if let Some(&minor) = self.regional_prices.get(home_currency.as_str()) {
            if let Ok(amount_minor) = MinorUnitAmount::new(minor) {
                return ResolvedPlanPrice {
                    amount_minor,
                    currency: home_currency,
                    source: PriceResolutionSource::LocalRegional,
                };
            }
        }

        // 2. Fallback base price
        let (base_currency, base_minor) = IsoCurrencyCode::parse(&self.default_currency)
            .ok()
            .and_then(|c| {
                MinorUnitAmount::new(self.default_price_minor)
                    .ok()
                    .map(|m| (c, m))
            })
            .or_else(|| {
                let usd = IsoCurrencyCode::parse("USD").expect("USD valid");
                self.regional_prices
                    .get("USD")
                    .and_then(|&m| MinorUnitAmount::new(m).ok())
                    .map(|m| (usd, m))
            })
            .unwrap_or((home_currency, MinorUnitAmount::ZERO));

        if base_currency == home_currency {
            return ResolvedPlanPrice {
                amount_minor: base_minor,
                currency: base_currency,
                source: PriceResolutionSource::DefaultFallback,
            };
        }

        // 3. Convert base price to home_currency via FX snapshot
        if let Ok(converted) = convert_minor_amount(base_minor, base_currency, home_currency, fx) {
            return ResolvedPlanPrice {
                amount_minor: converted,
                currency: home_currency,
                source: PriceResolutionSource::ConvertedFromFx {
                    base_currency,
                    base_minor,
                },
            };
        }

        // 4. Last-resort fallback
        ResolvedPlanPrice {
            amount_minor: base_minor,
            currency: base_currency,
            source: PriceResolutionSource::DefaultFallback,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogService {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default = "default_other_category")]
    pub category: ServiceCategory,
    #[serde(default = "default_global_region")]
    pub region: ServiceRegion,
    pub brand_color: String,
    pub text_color: String,
    pub monogram: String,
    #[serde(default)]
    pub cancel_url: String,
    #[serde(default)]
    pub cancel_steps_hint: String,
    pub plans: Vec<CatalogPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDocument {
    pub schema_version: u32,
    pub revision: u64,
    pub updated_at: String,
    pub services: Vec<CatalogService>,
}

impl CatalogDocument {
    pub fn validate(&self) -> Result<(), CatalogError> {
        if self.schema_version != CATALOG_SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchemaVersion(self.schema_version));
        }
        if self.services.is_empty() || self.services.len() > MAX_CATALOG_SERVICES {
            return Err(CatalogError::ValidationFailed(format!(
                "services count {} out of allowed range 1..={MAX_CATALOG_SERVICES}",
                self.services.len()
            )));
        }

        let mut seen_slugs = HashSet::with_capacity(self.services.len());
        for svc in &self.services {
            let slug = ServiceSlug::parse(&svc.slug)
                .map_err(|e| CatalogError::ValidationFailed(e.to_string()))?;
            if !seen_slugs.insert(slug.as_str().to_string()) {
                return Err(CatalogError::ValidationFailed(format!(
                    "duplicate service slug: {}",
                    svc.slug
                )));
            }
            let name_len = svc.name.trim().len();
            if name_len == 0 || name_len > 80 {
                return Err(CatalogError::ValidationFailed(format!(
                    "invalid name length for {}",
                    svc.slug
                )));
            }
            let mono_len = svc.monogram.trim().chars().count();
            if mono_len == 0 || mono_len > 4 {
                return Err(CatalogError::ValidationFailed(format!(
                    "invalid monogram for {}",
                    svc.slug
                )));
            }
            HexColor::parse(&svc.brand_color)
                .map_err(|e| CatalogError::ValidationFailed(e.to_string()))?;
            HexColor::parse(&svc.text_color)
                .map_err(|e| CatalogError::ValidationFailed(e.to_string()))?;
            if !svc.cancel_url.is_empty() {
                SafeHttpUrl::parse(&svc.cancel_url)
                    .map_err(|e| CatalogError::ValidationFailed(e.to_string()))?;
            }
            if svc.cancel_steps_hint.len() > 300 {
                return Err(CatalogError::ValidationFailed(format!(
                    "cancel_steps_hint too long for {}",
                    svc.slug
                )));
            }
            if svc.plans.is_empty() || svc.plans.len() > MAX_PLANS_PER_SERVICE {
                return Err(CatalogError::ValidationFailed(format!(
                    "plans count {} out of range for {}",
                    svc.plans.len(),
                    svc.slug
                )));
            }

            let mut seen_plan_ids = HashSet::with_capacity(svc.plans.len());
            for plan in &svc.plans {
                let id_len = plan.id.trim().len();
                let label_len = plan.label.trim().len();
                if id_len == 0 || id_len > 64 {
                    return Err(CatalogError::ValidationFailed(format!(
                        "invalid plan id in {}",
                        svc.slug
                    )));
                }
                if !seen_plan_ids.insert(plan.id.as_str()) {
                    return Err(CatalogError::ValidationFailed(format!(
                        "duplicate plan id {} in {}",
                        plan.id, svc.slug
                    )));
                }
                if label_len == 0 || label_len > 64 {
                    return Err(CatalogError::ValidationFailed(format!(
                        "invalid plan label in {}/{}",
                        svc.slug, plan.id
                    )));
                }
                IsoCurrencyCode::parse(&plan.default_currency)
                    .map_err(|e| CatalogError::ValidationFailed(e.to_string()))?;
                if plan.default_price_minor < 0 {
                    return Err(CatalogError::ValidationFailed(format!(
                        "negative default_price_minor in {}/{}",
                        svc.slug, plan.id
                    )));
                }
                for (code, &minor) in &plan.regional_prices {
                    IsoCurrencyCode::parse(code)
                        .map_err(|e| CatalogError::ValidationFailed(e.to_string()))?;
                    if minor < 0 {
                        return Err(CatalogError::ValidationFailed(format!(
                            "negative regional price for {code} in {}/{}",
                            svc.slug, plan.id
                        )));
                    }
                }
                if plan.trial_days.is_some_and(|d| d == 0 || d > 365) {
                    return Err(CatalogError::ValidationFailed(format!(
                        "invalid trial_days in {}/{}",
                        svc.slug, plan.id
                    )));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogCategoryFilter {
    All,
    Streaming,
    Ai,
    Music,
    Productivity,
    Cloud,
    Gaming,
    Telecom,
    RentAndBills,
    GymAndHealth,
    Family,
    Insurance,
    Transport,
    Other,
}

impl CatalogCategoryFilter {
    pub fn matches(self, category: ServiceCategory) -> bool {
        match self {
            Self::All => true,
            Self::Streaming => category == ServiceCategory::Streaming,
            Self::Ai => category == ServiceCategory::Ai,
            Self::Music => category == ServiceCategory::Music,
            Self::Productivity => category == ServiceCategory::Productivity,
            Self::Cloud => category == ServiceCategory::Cloud,
            Self::Gaming => category == ServiceCategory::Gaming,
            Self::Telecom => category == ServiceCategory::Telecom,
            Self::RentAndBills => {
                matches!(
                    category,
                    ServiceCategory::Housing | ServiceCategory::Utilities
                )
            }
            Self::GymAndHealth => category == ServiceCategory::Fitness,
            Self::Family => category == ServiceCategory::Family,
            Self::Insurance => category == ServiceCategory::Insurance,
            Self::Transport => category == ServiceCategory::Transport,
            Self::Other => matches!(
                category,
                ServiceCategory::News | ServiceCategory::Shopping | ServiceCategory::Other
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogSource {
    Embedded,
    CachedRemote { updated_at: String, revision: u64 },
    LiveRemote { updated_at: String, revision: u64 },
}

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("catalog JSON exceeds {max} byte limit (got {size})")]
    TooLarge { size: usize, max: usize },
    #[error("invalid catalog JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("unsupported catalog schemaVersion {0} (expected {CATALOG_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("catalog validation failed: {0}")]
    ValidationFailed(String),
    #[error("remote catalog revision {remote} is older than active revision {current}")]
    StaleRevision { remote: u64, current: u64 },
    #[error("cache I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn resolve_default_catalog_cache_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Renewpane").join("catalog_cache.json")
}

#[derive(Debug, Clone)]
pub struct CatalogRegistry {
    services: Vec<CatalogService>,
    slug_index: HashMap<String, usize>,
    revision: u64,
    updated_at: String,
    source: CatalogSource,
}

impl CatalogRegistry {
    fn from_document(doc: CatalogDocument, source: CatalogSource) -> Self {
        let mut slug_index = HashMap::with_capacity(doc.services.len());
        for (idx, svc) in doc.services.iter().enumerate() {
            slug_index.insert(svc.slug.clone(), idx);
        }
        Self {
            services: doc.services,
            slug_index,
            revision: doc.revision,
            updated_at: doc.updated_at,
            source,
        }
    }

    fn parse_and_validate(raw_json: &str) -> Result<CatalogDocument, CatalogError> {
        if raw_json.len() > MAX_CATALOG_JSON_BYTES {
            return Err(CatalogError::TooLarge {
                size: raw_json.len(),
                max: MAX_CATALOG_JSON_BYTES,
            });
        }
        let doc: CatalogDocument = serde_json::from_str(raw_json)?;
        doc.validate()?;
        Ok(doc)
    }

    pub fn embedded() -> Self {
        let doc = Self::parse_and_validate(EMBEDDED_CATALOG_JSON)
            .expect("embedded catalog.json must be valid");
        Self::from_document(doc, CatalogSource::Embedded)
    }

    pub fn embedded_static() -> &'static Self {
        static EMBEDDED: std::sync::OnceLock<CatalogRegistry> = std::sync::OnceLock::new();
        EMBEDDED.get_or_init(Self::embedded)
    }

    pub fn load_or_embedded(cache_path: &Path) -> Self {
        let embedded = Self::embedded();
        let Ok(meta) = fs::metadata(cache_path) else {
            return embedded;
        };
        if meta.len() > MAX_CATALOG_JSON_BYTES as u64 {
            return embedded;
        }
        let Ok(raw) = fs::read_to_string(cache_path) else {
            return embedded;
        };
        let Ok(doc) = Self::parse_and_validate(&raw) else {
            return embedded;
        };
        if doc.revision < embedded.revision {
            return embedded;
        }
        let source = CatalogSource::CachedRemote {
            updated_at: doc.updated_at.clone(),
            revision: doc.revision,
        };
        Self::from_document(doc, source)
    }

    pub fn apply_remote_json(
        &mut self,
        raw_json: &str,
        cache_path: Option<&Path>,
    ) -> Result<usize, CatalogError> {
        let doc = Self::parse_and_validate(raw_json)?;
        if doc.revision < self.revision {
            return Err(CatalogError::StaleRevision {
                remote: doc.revision,
                current: self.revision,
            });
        }

        if let Some(path) = cache_path {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            let tmp_name = format!(
                "{}.tmp",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("catalog_cache.json")
            );
            let tmp_path = path.with_file_name(tmp_name);
            let mut file = fs::File::create(&tmp_path)?;
            file.write_all(raw_json.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp_path, path)?;
        }

        let count = doc.services.len();
        let source = CatalogSource::LiveRemote {
            updated_at: doc.updated_at.clone(),
            revision: doc.revision,
        };
        *self = Self::from_document(doc, source);
        Ok(count)
    }

    pub fn services(&self) -> &[CatalogService] {
        &self.services
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn updated_at(&self) -> &str {
        &self.updated_at
    }

    pub fn source(&self) -> &CatalogSource {
        &self.source
    }

    pub fn find_by_slug(&self, slug: &str) -> Option<&CatalogService> {
        self.slug_index
            .get(slug)
            .and_then(|&i| self.services.get(i))
    }

    pub fn primary_plan(svc: &CatalogService) -> &CatalogPlan {
        svc.plans
            .iter()
            .find(|p| p.popular)
            .unwrap_or(&svc.plans[0])
    }

    pub fn has_local_price(svc: &CatalogService, home_currency: IsoCurrencyCode) -> bool {
        let code = home_currency.as_str();
        svc.plans
            .iter()
            .any(|p| p.regional_prices.contains_key(code) || p.default_currency == code)
    }

    pub fn primary_plan_for_currency(
        svc: &CatalogService,
        home_currency: IsoCurrencyCode,
    ) -> &CatalogPlan {
        let code = home_currency.as_str();
        let is_local =
            |p: &&CatalogPlan| p.regional_prices.contains_key(code) || p.default_currency == code;
        svc.plans
            .iter()
            .find(|p| p.popular && is_local(p))
            .or_else(|| {
                svc.plans
                    .iter()
                    .find(|p| p.cycle == RecurringCycleKind::Monthly && is_local(p))
            })
            .or_else(|| svc.plans.iter().find(|p| is_local(p)))
            .unwrap_or_else(|| Self::primary_plan(svc))
    }

    pub fn search(&self, query: &str, filter: CatalogCategoryFilter) -> Vec<&CatalogService> {
        let q = query.trim().to_ascii_lowercase();
        self.services
            .iter()
            .filter(|svc| {
                if !filter.matches(svc.category) {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                svc.name.to_ascii_lowercase().contains(&q)
                    || svc.slug.to_ascii_lowercase().contains(&q)
                    || svc
                        .aliases
                        .iter()
                        .any(|a| a.to_ascii_lowercase().contains(&q))
            })
            .collect()
    }
}
