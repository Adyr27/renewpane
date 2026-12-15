pub mod brand_icons;
pub mod eclipse_fold;
pub mod services;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{brand_icons, eclipse_fold, services::CatalogRegistry};
    use crate::domain::ids::ServiceSlug;
    use crate::domain::subscription::ServiceCategory;

    #[test]
    fn embedded_catalog_has_100_percent_brand_icon_coverage_and_40_custom_icons() {
        let reg = CatalogRegistry::embedded();
        assert_eq!(reg.services().len(), 87);
        assert_eq!(brand_icons::BRAND_ICONS.len(), 87);
        assert_eq!(brand_icons::CUSTOM_ICONS.len(), 40);
        assert!(eclipse_fold::ECLIPSE_FOLD_SVG_DARK.contains("<svg"));
        assert!(eclipse_fold::ECLIPSE_FOLD_SVG_LIGHT.contains("<svg"));

        // 100% coverage: every catalog service has a crisp brand icon
        let mut seen_brand = HashSet::new();
        for svc in reg.services() {
            assert!(
                brand_icons::get_brand_icon(&svc.slug).is_some(),
                "missing brand icon for catalog service {}",
                svc.slug
            );
            assert!(
                brand_icons::find_brand_icon(&svc.slug).is_some(),
                "find_brand_icon failed for catalog service {}",
                svc.slug
            );
            assert!(seen_brand.insert(svc.slug.as_str()));
        }

        // Every BRAND_ICONS entry exists in the catalog
        for icon in brand_icons::BRAND_ICONS {
            assert!(
                reg.find_by_slug(icon.slug).is_some(),
                "missing catalog service for brand icon {}",
                icon.slug
            );
            assert!(!icon.path.trim().is_empty());
        }

        // All 40 custom icons have unique valid ServiceSlug values and non-empty SVG paths
        let mut seen_custom = HashSet::new();
        for custom in brand_icons::CUSTOM_ICONS {
            assert!(custom.slug.starts_with("icon-"));
            assert!(
                ServiceSlug::parse(custom.slug).is_ok(),
                "invalid custom icon slug {}",
                custom.slug
            );
            assert!(
                seen_custom.insert(custom.slug),
                "duplicate custom icon slug {}",
                custom.slug
            );
            assert!(!custom.label.trim().is_empty());
            assert_eq!(custom.view_box, "0 0 24 24");
            assert!(!custom.path.trim().is_empty());
            assert!(brand_icons::find_brand_icon(custom.slug).is_some());
        }

        // Every ServiceCategory maps to a valid custom icon slug
        for cat in ServiceCategory::ALL {
            let slug = brand_icons::default_icon_slug_for_category(cat);
            assert!(
                brand_icons::get_custom_icon(slug).is_some(),
                "missing default custom icon {slug} for {cat:?}"
            );
        }
    }
}
