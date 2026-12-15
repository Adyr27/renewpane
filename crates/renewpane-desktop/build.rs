fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/renewpane.ico");
        res.set("ProductName", "Renewpane");
        res.set(
            "FileDescription",
            "Renewpane — Subscriptions & Free Trials, Offline",
        );
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows icon resource: {err}");
        }
    }
}
