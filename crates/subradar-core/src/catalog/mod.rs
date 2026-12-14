pub mod brand_icons;
pub mod eclipse_fold;
pub mod services;

#[cfg(test)]
mod tests {
    use super::{brand_icons, eclipse_fold, services};

    #[test]
    fn catalog_has_67_services_and_67_brand_icons_plus_eclipse_fold_equals_68_svgs() {
        assert_eq!(services::CATALOG_SERVICES.len(), 67);
        assert_eq!(brand_icons::BRAND_ICONS.len(), 67);
        assert!(eclipse_fold::ECLIPSE_FOLD_SVG_DARK.contains("<svg"));
        assert!(eclipse_fold::ECLIPSE_FOLD_SVG_LIGHT.contains("<svg"));
        // Every catalog service has a matching brand icon entry
        for svc in services::CATALOG_SERVICES {
            assert!(
                brand_icons::get_brand_icon(svc.slug).is_some(),
                "missing brand icon for {}",
                svc.slug
            );
        }
    }
}
