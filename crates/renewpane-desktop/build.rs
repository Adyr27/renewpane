fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/renewpane.ico");
        res.set("ProductName", "Renewpane");
        res.set(
            "FileDescription",
            "Renewpane — Private Bills & Free Trials (AGPLv3)",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 Adyr27 — AGPLv3");
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows icon resource: {err}");
        }
    }
}
