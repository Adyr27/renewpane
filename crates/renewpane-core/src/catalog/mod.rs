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

    fn srgb_channel_to_linear(c: u8) -> f64 {
        let s = f64::from(c) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(hex: &str) -> f64 {
        let h = hex.strip_prefix('#').expect("hex must start with #");
        assert_eq!(h.len(), 6, "invalid hex length: {hex}");
        let r = u8::from_str_radix(&h[0..2], 16).unwrap();
        let g = u8::from_str_radix(&h[2..4], 16).unwrap();
        let b = u8::from_str_radix(&h[4..6], 16).unwrap();
        0.2126 * srgb_channel_to_linear(r)
            + 0.7152 * srgb_channel_to_linear(g)
            + 0.0722 * srgb_channel_to_linear(b)
    }

    fn contrast_ratio(a: &str, b: &str) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn all_brand_and_custom_icons_are_valid_vectors_and_wcag_aa_contrasted() {
        const DARK_SURFACE: &str = "#1C1B19";
        const LIGHT_SURFACE: &str = "#EAE5DC";

        let mut contrast_failures = Vec::new();

        for icon in brand_icons::BRAND_ICONS {
            assert_eq!(
                icon.view_box, "0 0 24 24",
                "icon {} viewBox must be 0 0 24 24",
                icon.slug
            );
            assert!(
                icon.path.len() >= 18,
                "icon {} path suspiciously tiny ({} chars)",
                icon.slug,
                icon.path.len()
            );
            assert!(
                !icon.path.to_ascii_lowercase().contains("<text"),
                "icon {} must not contain <text>",
                icon.slug
            );
            assert!(
                icon.path.contains('M') || icon.path.contains('m'),
                "icon {} path must contain moveto command",
                icon.slug
            );

            let dark_fill = icon.fill_hex_for_mode(false);
            let light_fill = icon.fill_hex_for_mode(true);
            let dc = contrast_ratio(dark_fill, DARK_SURFACE);
            let lc = contrast_ratio(light_fill, LIGHT_SURFACE);
            if dc < 3.0 {
                contrast_failures.push(format!(
                    "{} dark {} vs {} = {:.2}:1",
                    icon.slug, dark_fill, DARK_SURFACE, dc
                ));
            }
            if lc < 3.0 {
                contrast_failures.push(format!(
                    "{} light {} vs {} = {:.2}:1",
                    icon.slug, light_fill, LIGHT_SURFACE, lc
                ));
            }
        }

        for custom in brand_icons::CUSTOM_ICONS {
            assert_eq!(custom.view_box, "0 0 24 24");
            assert!(
                custom.path.len() >= 30,
                "custom icon {} path suspiciously tiny ({} chars)",
                custom.slug,
                custom.path.len()
            );
            assert!(
                !custom.path.to_ascii_lowercase().contains("<text"),
                "custom icon {} must not contain <text>",
                custom.slug
            );
            assert!(custom.path.contains('M') || custom.path.contains('m'));
        }

        assert!(
            contrast_failures.is_empty(),
            "Brand icons failing WCAG graphical non-text >= 3.0:1:\n{}",
            contrast_failures.join("\n")
        );
    }
}
