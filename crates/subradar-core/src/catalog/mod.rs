pub mod brand_icons;
pub mod eclipse_fold;
pub mod services;

#[cfg(test)]
mod tests {
    use super::{brand_icons, eclipse_fold, services::CatalogRegistry};

    #[test]
    fn embedded_catalog_has_at_least_80_services_and_preserves_67_brand_icons() {
        let reg = CatalogRegistry::embedded();
        assert!(reg.services().len() >= 80);
        assert_eq!(brand_icons::BRAND_ICONS.len(), 67);
        assert!(eclipse_fold::ECLIPSE_FOLD_SVG_DARK.contains("<svg"));
        assert!(eclipse_fold::ECLIPSE_FOLD_SVG_LIGHT.contains("<svg"));

        // Every legacy 67 SVG brand icon slug still exists in the embedded catalog
        for icon in brand_icons::BRAND_ICONS {
            assert!(
                reg.find_by_slug(icon.slug).is_some(),
                "missing catalog service for legacy brand icon {}",
                icon.slug
            );
            assert!(brand_icons::get_brand_icon(icon.slug).is_some());
        }
    }
}
