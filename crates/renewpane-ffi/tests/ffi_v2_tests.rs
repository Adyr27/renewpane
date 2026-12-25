use std::ffi::CStr;

use renewpane_ffi::{renewpane_call, renewpane_free_string};
use serde_json::{json, Value};

unsafe fn call_json(method: &str, req: &Value) -> Value {
    let req_s = req.to_string();
    let ptr = renewpane_call(method.as_ptr(), method.len(), req_s.as_ptr(), req_s.len());
    assert!(!ptr.is_null());
    let text = CStr::from_ptr(ptr).to_str().unwrap().to_string();
    renewpane_free_string(ptr);
    serde_json::from_str(&text).unwrap()
}

#[test]
fn ffi_v2_crypto_vault_sync_and_icon_contrast_roundtrips() {
    unsafe {
        // Initialize fresh temp DB
        let tmp_db =
            std::env::temp_dir().join(format!("renewpane_ffi_v2_{}.db", uuid::Uuid::new_v4()));
        let init = call_json(
            "engine.init",
            &json!({
                "mode": "file",
                "dbPath": tmp_db.to_string_lossy(),
            }),
        );
        assert_eq!(init["ok"], true);
        assert_eq!(init["data"]["schemaVersion"], 5);
        assert_eq!(init["data"]["coreVersion"], "2.0.2");

        // 1. catalog.icons exposes darkHex & lightHex metadata for all 87 brand icons
        let icons = call_json("catalog.icons", &json!({}));
        assert_eq!(icons["ok"], true);
        let brands = icons["data"]["brand"].as_array().unwrap();
        assert_eq!(brands.len(), 87);
        let disney = brands.iter().find(|b| b["slug"] == "disney-plus").unwrap();
        assert_eq!(disney["darkHex"], "#8AB4FF");
        let viu = brands.iter().find(|b| b["slug"] == "viu").unwrap();
        assert_eq!(viu["lightHex"], "#A17200");

        // 2. settings.get defaults supportUrl to DEFAULT_SUPPORT_URL; settings.update allows override
        let initial_settings = call_json("settings.get", &json!({}));
        assert_eq!(initial_settings["ok"], true);
        assert_eq!(
            initial_settings["data"]["supportUrl"],
            "https://buymeacoffee.com/adyyyyr"
        );

        let upd = call_json(
            "settings.update",
            &json!({
                "patch": {
                    "themeMode": "light",
                    "surfaceStyle": "liquid_glass",
                    "glassAccent": "clear_glass",
                    "supportUrl": "https://github.com/Adyr27/renewpane"
                }
            }),
        );
        assert_eq!(upd["ok"], true);
        assert_eq!(upd["data"]["themeMode"], "light");
        assert_eq!(upd["data"]["surfaceStyle"], "liquid_glass");
        assert_eq!(upd["data"]["glassAccent"], "clear_glass");
        assert_eq!(
            upd["data"]["supportUrl"],
            "https://github.com/Adyr27/renewpane"
        );

        // 3. crypto.generateKey -> validateKey -> verifyWords sets e2eKeyVerified
        let gen = call_json("crypto.generateKey", &json!({}));
        assert_eq!(gen["ok"], true);
        let words: Vec<String> = gen["data"]["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert_eq!(words.len(), 24);
        let indices: Vec<usize> = gen["data"]["verifyIndices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect();
        assert_eq!(indices.len(), 3);
        let phrase = words.join(" ");

        let val_ok = call_json("crypto.validateKey", &json!({ "mnemonic": phrase }));
        assert_eq!(val_ok["data"]["valid"], true);
        let val_bad = call_json("crypto.validateKey", &json!({ "mnemonic": "nope nope" }));
        assert_eq!(val_bad["data"]["valid"], false);

        let ver = call_json(
            "crypto.verifyWords",
            &json!({
                "mnemonic": phrase,
                "checks": [
                    { "index": indices[0], "word": words[indices[0] - 1] },
                    { "index": indices[1], "word": words[indices[1] - 1] },
                    { "index": indices[2], "word": words[indices[2] - 1] },
                ]
            }),
        );
        assert_eq!(ver["ok"], true);
        assert_eq!(ver["data"]["verified"], true);
        let s_after = call_json("settings.get", &json!({}));
        assert_eq!(s_after["data"]["e2eKeyVerified"], true);

        // 4. Add a bill, export encrypted vault, import into second DB via vault.importAuto
        let add = call_json(
            "subs.upsert",
            &json!({
                "draft": {
                    "name": "Encrypted Netflix",
                    "serviceSlug": "netflix",
                    "category": "streaming",
                    "amountMinor": 1599,
                    "currencyCode": "USD",
                    "cycle": {
                        "kind": "monthly",
                        "dayOfMonth": 15,
                        "anchorDate": "2026-12-15"
                    }
                },
                "today": "2026-12-21"
            }),
        );
        assert_eq!(add["ok"], true);

        let exp = call_json(
            "vault.exportEncrypted",
            &json!({
                "mnemonic": phrase,
                "exportedAt": "2026-12-21T10:00:00Z",
                "today": "2026-12-21"
            }),
        );
        assert_eq!(exp["ok"], true);
        assert_eq!(exp["data"]["count"], 1);
        let b64 = exp["data"]["bytesBase64"].as_str().unwrap().to_string();
        assert!(exp["data"]["fileName"]
            .as_str()
            .unwrap()
            .ends_with(".renewpane"));

        // Second fresh DB imports encrypted vault & merges via sync.folder.mergeBytes
        let tmp_db2 =
            std::env::temp_dir().join(format!("renewpane_ffi_v2_b_{}.db", uuid::Uuid::new_v4()));
        let init2 = call_json(
            "engine.init",
            &json!({
                "mode": "file",
                "dbPath": tmp_db2.to_string_lossy(),
            }),
        );
        assert_eq!(init2["ok"], true);

        let imp = call_json(
            "vault.importAuto",
            &json!({
                "bytesBase64": b64,
                "mnemonic": phrase
            }),
        );
        assert_eq!(imp["ok"], true);
        assert_eq!(imp["data"]["format"], "rpnv_v1");
        assert_eq!(imp["data"]["added"], 1);
        assert_eq!(imp["data"]["total"], 1);

        let folder_push = call_json(
            "sync.folder.mergeBytes",
            &json!({
                "remoteBytesBase64": null,
                "mnemonic": phrase
            }),
        );
        assert_eq!(folder_push["ok"], true);
        assert_eq!(folder_push["data"]["changed"], true);

        // 5. WebDAV validation & Strict Offline Mode guard
        let ok_dav = call_json(
            "sync.webdav.validateUrl",
            &json!({ "url": "https://cloud.example.com/dav/" }),
        );
        assert_eq!(ok_dav["data"]["allowed"], true);
        let bad_dav = call_json(
            "sync.webdav.validateUrl",
            &json!({ "url": "http://169.254.169.254/latest" }),
        );
        assert_eq!(bad_dav["data"]["allowed"], false);

        call_json(
            "settings.update",
            &json!({ "patch": { "strictOffline": true } }),
        );
        let off_dav = call_json(
            "sync.webdav.validateUrl",
            &json!({ "url": "https://cloud.example.com/dav/" }),
        );
        assert_eq!(off_dav["data"]["allowed"], false);
        let off_wifi = call_json("sync.wifi.startHost", &json!({ "timeoutSecs": 30 }));
        assert_eq!(off_wifi["ok"], false);
        assert_eq!(off_wifi["code"], "offline_blocked");

        call_json("engine.close", &json!({}));
        let _ = std::fs::remove_file(&tmp_db);
        let _ = std::fs::remove_file(&tmp_db2);
    }
}
