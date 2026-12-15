use std::ffi::CStr;

use renewpane_core::catalog::brand_icons::find_brand_icon;
use renewpane_core::domain::ids::{IsoDate, IsoTimestamp};
use renewpane_ffi::fixtures::{seed_rich_fixture, seed_stress_fixture};
use renewpane_ffi::{
    dispatch_guarded, renewpane_abi_version, renewpane_call, renewpane_free_string,
    MAX_REQUEST_BYTES,
};
use serde_json::Value;

unsafe fn call_json(method: &str, req: &str) -> Value {
    let ptr = renewpane_call(method.as_ptr(), method.len(), req.as_ptr(), req.len());
    assert!(!ptr.is_null());
    let text = CStr::from_ptr(ptr).to_str().unwrap().to_string();
    renewpane_free_string(ptr);
    serde_json::from_str(&text).unwrap()
}

#[test]
fn ffi_abi_boundary_checks_and_roundtrips() {
    // 1. abi version & free(null)
    unsafe {
        renewpane_free_string(std::ptr::null_mut());
        let ver_ptr = renewpane_abi_version();
        let ver_str = CStr::from_ptr(ver_ptr).to_str().unwrap().to_string();
        renewpane_free_string(ver_ptr);
        let ver_val: Value = serde_json::from_str(&ver_str).unwrap();
        assert_eq!(ver_val["ok"], true);
        assert_eq!(ver_val["data"]["abi"], 1);
    }

    // 2. null method pointer -> invalid_input
    unsafe {
        let ptr = renewpane_call(std::ptr::null(), 5, std::ptr::null(), 0);
        let v: Value = serde_json::from_str(CStr::from_ptr(ptr).to_str().unwrap()).unwrap();
        renewpane_free_string(ptr);
        assert_eq!(v["ok"], false);
        assert_eq!(v["code"], "invalid_input");
    }

    // 3. non-UTF-8 -> invalid_input
    unsafe {
        let bad = [0xff_u8, 0xfe_u8];
        let ptr = renewpane_call(bad.as_ptr(), bad.len(), std::ptr::null(), 0);
        let v: Value = serde_json::from_str(CStr::from_ptr(ptr).to_str().unwrap()).unwrap();
        renewpane_free_string(ptr);
        assert_eq!(v["ok"], false);
        assert_eq!(v["code"], "invalid_input");
    }

    // 4. req_len > 12 MiB -> too_large without reading dangling pointer
    unsafe {
        let dangling = std::ptr::NonNull::<u8>::dangling().as_ptr();
        let m = b"engine.close";
        let ptr = renewpane_call(m.as_ptr(), m.len(), dangling, MAX_REQUEST_BYTES + 1);
        let v: Value = serde_json::from_str(CStr::from_ptr(ptr).to_str().unwrap()).unwrap();
        renewpane_free_string(ptr);
        assert_eq!(v["ok"], false);
        assert_eq!(v["code"], "too_large");
    }

    // 5. unknown method -> unknown_method
    unsafe {
        let v = call_json("nope.unknown", "{}");
        assert_eq!(v["ok"], false);
        assert_eq!(v["code"], "unknown_method");
    }

    // 6. panic guard -> internal
    let panicked = dispatch_guarded(|| -> Result<Value, renewpane_ffi::error::FfiError> {
        panic!("boom");
    });
    let pv: Value = serde_json::from_str(&panicked).unwrap();
    assert_eq!(pv["ok"], false);
    assert_eq!(pv["code"], "internal");

    // 7. screenshot init -> subs.list >= 11 items
    unsafe {
        let init = call_json(
            "engine.init",
            r#"{"mode":"screenshot","fixture":"rich","today":"2026-12-15"}"#,
        );
        assert_eq!(init["ok"], true);
        assert_eq!(init["data"]["schemaVersion"], 4);

        let subs = call_json("subs.list", r#"{"today":"2026-12-15"}"#);
        assert_eq!(subs["ok"], true);
        assert!(subs["data"]["items"].as_array().unwrap().len() >= 11);

        // 8. strict offline -> catalog.applyRemote returns offline_blocked
        let upd = call_json("settings.update", r#"{"patch":{"strictOffline":true}}"#);
        assert_eq!(upd["ok"], true);
        let blocked = call_json("catalog.applyRemote", r#"{"rawJson":"{}"}"#);
        assert_eq!(blocked["ok"], false);
        assert_eq!(blocked["code"], "offline_blocked");

        // 9. backup.export -> fresh DB -> backup.import round trip with samples excluded
        let exported = call_json(
            "backup.export",
            r#"{"exportedAt":"2026-12-15T10:00:00Z","today":"2026-12-15"}"#,
        );
        assert_eq!(exported["ok"], true);
        let raw_json = exported["data"]["json"].as_str().unwrap().to_string();
        assert_eq!(exported["data"]["count"], 12);

        // Re-init fresh in-memory via temp file, load samples, then import backup
        let tmp_db =
            std::env::temp_dir().join(format!("renewpane_ffi_backup_{}.db", uuid::Uuid::new_v4()));
        let init_file = call_json(
            "engine.init",
            &serde_json::json!({
                "mode": "file",
                "dbPath": tmp_db.to_string_lossy(),
            })
            .to_string(),
        );
        assert_eq!(init_file["ok"], true);
        assert_eq!(init_file["data"]["isFreshInstall"], true);

        let samples = call_json("onboarding.loadSamples", r#"{"today":"2026-12-15"}"#);
        assert_eq!(samples["ok"], true);
        assert_eq!(samples["data"]["added"], 3);

        let imported = call_json(
            "backup.import",
            &serde_json::json!({ "rawJson": raw_json }).to_string(),
        );
        assert_eq!(imported["ok"], true);
        assert_eq!(imported["data"]["added"], 12);
        assert_eq!(imported["data"]["total"], 12);

        // Clean up
        call_json("engine.close", "{}");
        let _ = std::fs::remove_file(&tmp_db);
    }
}

#[test]
fn all_fixture_icon_slugs_exist_in_brand_or_custom_icons() {
    let today = IsoDate::parse("2026-12-15").unwrap();
    let now = IsoTimestamp::parse("2026-12-15T10:00:00Z").unwrap();
    for sub in seed_rich_fixture(today, now)
        .into_iter()
        .chain(seed_stress_fixture(today, now))
    {
        let slug = sub.service_slug.expect("fixture has slug");
        assert!(
            find_brand_icon(slug.as_str()).is_some(),
            "missing icon for fixture slug: {}",
            slug.as_str()
        );
    }
}
