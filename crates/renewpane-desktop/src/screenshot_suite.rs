use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use renewpane_core::domain::ids::{
    HexColor, IsoCurrencyCode, IsoDate, IsoTimestamp, MinorUnitAmount, SafeHttpUrl, ServiceSlug,
    SubscriptionId,
};
use renewpane_core::domain::subscription::{
    BillingCycle, CustomIntervalUnit, RecurringCycleKind, ServiceCategory, Subscription,
    SubscriptionStatus,
};

use crate::theme::palette::srgb_channel_to_linear;

#[derive(Debug, Clone)]
pub struct ScreenshotRunner {
    pub output_dir: PathBuf,
    pub step: usize,
}

impl ScreenshotRunner {
    pub fn new(output_dir: PathBuf) -> Self {
        Self {
            output_dir,
            step: 0,
        }
    }

    pub fn current_filename(&self) -> Option<&'static str> {
        match self.step {
            0 => Some("01-cockpit-dark-glass.png"),
            1 => Some("02-cockpit-light-glass.png"),
            2 => Some("03-cockpit-dark-matte.png"),
            3 => Some("04-cockpit-light-matte.png"),
            4 => Some("05-settings-appearance-dark.png"),
            5 => Some("06-settings-sync-e2e-dark.png"),
            6 => Some("07-accent-coral-dark.png"),
            7 => Some("08-accent-sage-light.png"),
            8 => Some("09-showcase-services.png"),
            9 => Some("10-showcase-plans.png"),
            10 => Some("11-showcase-custom.png"),
            11 => Some("12-settings-general-support.png"),
            12 => Some("13-privacy-frost-dark.png"),
            13 => Some("05-settings-appearance-light.png"),
            14 => Some("06-settings-sync-e2e-light.png"),
            15 => Some("09-showcase-services-light.png"),
            16 => Some("10-showcase-plans-light.png"),
            17 => Some("11-showcase-custom-light.png"),
            _ => None,
        }
    }
}

pub fn seed_preview_subscriptions(now_utc: DateTime<Utc>) -> Vec<Subscription> {
    let now_ts = IsoTimestamp::from_utc(now_utc);
    let today_naive = now_utc.date_naive();
    let trial_end = IsoDate::from_naive(today_naive + Duration::days(2));
    let anchor_netflix = IsoDate::from_naive(today_naive + Duration::days(1));
    let anchor_gym = IsoDate::from_naive(
        NaiveDate::from_ymd_opt(today_naive.year(), today_naive.month(), 3).unwrap_or(today_naive),
    );
    let anchor_rent = IsoDate::from_naive(
        NaiveDate::from_ymd_opt(today_naive.year(), today_naive.month(), 1).unwrap_or(today_naive),
    );
    let anchor_spotify = IsoDate::from_naive(today_naive + Duration::days(4));
    let anchor_chatgpt = IsoDate::from_naive(today_naive + Duration::days(6));
    let anchor_disney = IsoDate::from_naive(
        NaiveDate::from_ymd_opt(today_naive.year(), today_naive.month(), 10).unwrap_or(today_naive),
    );
    let anchor_canva = IsoDate::from_naive(
        NaiveDate::from_ymd_opt(today_naive.year(), today_naive.month(), 15).unwrap_or(today_naive),
    );

    vec![
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Adobe Creative Cloud".to_string(),
            service_slug: Some(ServiceSlug::parse("adobe-cc").unwrap()),
            category: ServiceCategory::Productivity,
            amount_minor: MinorUnitAmount::ZERO,
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Trial {
                duration_days: 7,
                trial_ends_on: trial_end,
                post_trial_cycle: RecurringCycleKind::Monthly,
                post_trial_amount_minor: MinorUnitAmount::new(5999).unwrap(),
                auto_renews: true,
            },
            status: SubscriptionStatus::Active,
            cancel_url: Some(SafeHttpUrl::parse("https://account.adobe.com/plans").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#FA0F00").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Netflix Standard".to_string(),
            service_slug: Some(ServiceSlug::parse("netflix").unwrap()),
            category: ServiceCategory::Streaming,
            amount_minor: MinorUnitAmount::new(1799).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: anchor_netflix.as_naive().day() as u8,
                anchor_date: anchor_netflix,
            },
            status: SubscriptionStatus::Active,
            cancel_url: Some(SafeHttpUrl::parse("https://www.netflix.com/cancelplan").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#E50914").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Monthly Rent".to_string(),
            service_slug: Some(ServiceSlug::parse("icon-home").unwrap()),
            category: ServiceCategory::Housing,
            amount_minor: MinorUnitAmount::new(125000).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: anchor_rent.as_naive().day() as u8,
                anchor_date: anchor_rent,
            },
            status: SubscriptionStatus::Active,
            cancel_url: None,
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#64748B").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Gym Membership".to_string(),
            service_slug: Some(ServiceSlug::parse("icon-dumbbell").unwrap()),
            category: ServiceCategory::Fitness,
            amount_minor: MinorUnitAmount::new(4500).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::CustomInterval {
                every: 2,
                unit: CustomIntervalUnit::Weeks,
                anchor_date: anchor_gym,
            },
            status: SubscriptionStatus::Active,
            cancel_url: None,
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#6E8A6A").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Spotify Duo".to_string(),
            service_slug: Some(ServiceSlug::parse("spotify").unwrap()),
            category: ServiceCategory::Music,
            amount_minor: MinorUnitAmount::new(1899).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: anchor_spotify.as_naive().day() as u8,
                anchor_date: anchor_spotify,
            },
            status: SubscriptionStatus::CancelQueued { queued_at: now_ts },
            cancel_url: Some(SafeHttpUrl::parse("https://www.spotify.com/account/").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#1DB954").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "ChatGPT Plus".to_string(),
            service_slug: Some(ServiceSlug::parse("openai-chatgpt").unwrap()),
            category: ServiceCategory::Ai,
            amount_minor: MinorUnitAmount::new(2000).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: anchor_chatgpt.as_naive().day() as u8,
                anchor_date: anchor_chatgpt,
            },
            status: SubscriptionStatus::Active,
            cancel_url: Some(SafeHttpUrl::parse("https://chatgpt.com/#settings").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#10A37F").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Disney+ Premium".to_string(),
            service_slug: Some(ServiceSlug::parse("disney-plus").unwrap()),
            category: ServiceCategory::Streaming,
            amount_minor: MinorUnitAmount::new(1599).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: anchor_disney.as_naive().day() as u8,
                anchor_date: anchor_disney,
            },
            status: SubscriptionStatus::Active,
            cancel_url: Some(SafeHttpUrl::parse("https://www.disneyplus.com/account").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#113CCF").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
        Subscription {
            id: SubscriptionId::new_v4(),
            name: "Canva Pro".to_string(),
            service_slug: Some(ServiceSlug::parse("canva").unwrap()),
            category: ServiceCategory::Productivity,
            amount_minor: MinorUnitAmount::new(1499).unwrap(),
            currency_code: IsoCurrencyCode::parse("USD").unwrap(),
            cycle: BillingCycle::Monthly {
                day_of_month: anchor_canva.as_naive().day() as u8,
                anchor_date: anchor_canva,
            },
            status: SubscriptionStatus::Active,
            cancel_url: Some(SafeHttpUrl::parse("https://www.canva.com/settings/billing").unwrap()),
            cancel_steps_hint: None,
            notes: String::new(),
            brand_color: HexColor::parse("#00C4CC").unwrap(),
            created_at: now_ts,
            updated_at: now_ts,
            deleted_at: None,
        },
    ]
}

pub fn linear_channel_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub fn composite_premul_over_studio_backdrop(
    width: u32,
    height: u32,
    rgba: &[u8],
    is_light: bool,
) -> Vec<u8> {
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected || width == 0 || height == 0 {
        return rgba.to_vec();
    }

    let w = width as f32;
    let h = height as f32;
    let mut out = Vec::with_capacity(expected);

    for y in 0..height {
        let ny = (y as f32 + 0.5) / h;
        for x in 0..width {
            let nx = (x as f32 + 0.5) / w;
            let idx = ((y as usize) * (width as usize) + (x as usize)) * 4;
            let r_u8 = rgba[idx];
            let g_u8 = rgba[idx + 1];
            let b_u8 = rgba[idx + 2];
            let a_u8 = rgba[idx + 3];

            if a_u8 == 255 {
                out.extend_from_slice(&[r_u8, g_u8, b_u8, 255]);
                continue;
            }

            let d1 = (nx - 0.24) * (nx - 0.24) + (ny - 0.18) * (ny - 0.18);
            let d2 = (nx - 0.78) * (nx - 0.78) + (ny - 0.76) * (ny - 0.76);
            let patch1 = (-d1 * 5.0).exp();
            let patch2 = (-d2 * 4.5).exp();
            let diag = 0.5 * nx + 0.5 * ny;

            let (bg_r, bg_g, bg_b) = if is_light {
                // Warm stone/parchment studio backdrop (#E2DCD2 base, #F8F5EE orb top-left, #D5CEC2 bottom-right)
                (
                    (0.761 + patch1 * 0.178 - patch2 * 0.096 - diag * 0.015).clamp(0.0, 1.0),
                    (0.716 + patch1 * 0.197 - patch2 * 0.098 - diag * 0.015).clamp(0.0, 1.0),
                    (0.644 + patch1 * 0.211 - patch2 * 0.105 - diag * 0.015).clamp(0.0, 1.0),
                )
            } else {
                // Deep obsidian studio backdrop (#121110 base, #2D2924 top-left, #23211E bottom-right — linear!)
                (
                    (0.00605 + patch1 * 0.0202 + patch2 * 0.0108).clamp(0.0, 1.0),
                    (0.00561 + patch1 * 0.0166 + patch2 * 0.0096).clamp(0.0, 1.0),
                    (0.00518 + patch1 * 0.0125 + patch2 * 0.0078).clamp(0.0, 1.0),
                )
            };

            let a = (f32::from(a_u8) / 255.0).clamp(0.0, 1.0);
            let inv_a = 1.0 - a;

            let fg_r = srgb_channel_to_linear(f32::from(r_u8) / 255.0);
            let fg_g = srgb_channel_to_linear(f32::from(g_u8) / 255.0);
            let fg_b = srgb_channel_to_linear(f32::from(b_u8) / 255.0);

            let out_r = (linear_channel_to_srgb(fg_r + bg_r * inv_a) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            let out_g = (linear_channel_to_srgb(fg_g + bg_g * inv_a) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            let out_b = (linear_channel_to_srgb(fg_b + bg_b * inv_a) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;

            out.extend_from_slice(&[out_r, out_g, out_b, 255]);
        }
    }

    out
}

pub fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(format!(
            "RGBA buffer size mismatch: got {}, expected {}",
            rgba.len(),
            expected
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }

    let stride = (width as usize) * 4 + 1;
    let mut raw = Vec::with_capacity(stride * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0u8); // Filter type 0 (None)
        let row_start = y * (width as usize) * 4;
        raw.extend_from_slice(&rgba[row_start..row_start + (width as usize) * 4]);
    }

    // Wrap raw scanlines in valid zlib stored-block stream (RFC 1950 + RFC 1951)
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78); // CMF: deflate, 32K window
    zlib.push(0x01); // FLG: no preset dict, FCHECK valid for 0x7801

    let mut pos = 0usize;
    while pos < raw.len() {
        let remain = raw.len() - pos;
        let chunk_len = remain.min(65_535);
        let is_final = u8::from(pos + chunk_len == raw.len());
        zlib.push(is_final);
        let len_u16 = chunk_len as u16;
        let nlen_u16 = !len_u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&nlen_u16.to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + chunk_len]);
        pos += chunk_len;
    }

    let adler = adler32(&raw);
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // color type RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    push_png_chunk(&mut out, b"IHDR", &ihdr);
    push_png_chunk(&mut out, b"IDAT", &zlib);
    push_png_chunk(&mut out, b"IEND", &[]);

    fs::write(path, &out).map_err(|e| format!("write PNG failed: {e}"))
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_rgba_png_produces_valid_png_signature_and_chunks() {
        let dir = std::env::temp_dir();
        let path = dir.join("renewpane_test_2x2.png");
        let rgba = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        write_rgba_png(&path, 2, 2, &rgba).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(bytes.windows(4).any(|w| w == b"IHDR"));
        assert!(bytes.windows(4).any(|w| w == b"IDAT"));
        assert!(bytes.windows(4).any(|w| w == b"IEND"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn composite_premul_over_studio_backdrop_preserves_opaque_and_avoids_dark_fringes() {
        // 2x2: opaque white, transparent black, 50% premul white, 50% premul emissive highlight
        let input = [
            255, 255, 255, 255, // opaque white
            0, 0, 0, 0, // fully transparent outside window corner
            188, 188, 188, 128, // ~50% premultiplied white (~0.5 linear in sRGB)
            240, 240, 240, 128, // emissive rim exceeding 50% alpha
        ];

        let dark_out = composite_premul_over_studio_backdrop(2, 2, &input, false);
        assert_eq!(dark_out.len(), 16);
        assert_eq!(&dark_out[0..4], &[255, 255, 255, 255]);
        // Transparent pixel takes studio backdrop with full alpha
        assert_eq!(dark_out[7], 255);
        assert!(dark_out[4] > 0 && dark_out[4] < 200);
        // Semi-transparent premultiplied white must remain strictly brighter than backdrop (no dark fringe)
        assert_eq!(dark_out[11], 255);
        assert!(dark_out[8] > dark_out[4]);
        // Emissive highlight must clamp cleanly without overflow
        assert_eq!(dark_out[15], 255);
        assert!(dark_out[12] >= dark_out[8]);

        let light_out = composite_premul_over_studio_backdrop(2, 2, &input, true);
        assert_eq!(light_out[7], 255);
        assert!(light_out[4] > dark_out[4]);
        assert!(light_out[8] > light_out[4]);
    }
}
