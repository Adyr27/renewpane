fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/subradar.ico");
        res.set("ProductName", "SubRadar");
        res.set(
            "FileDescription",
            "SubRadar — Subscription & Trial Bomb Radar",
        );
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows icon resource: {err}");
        }
    }
}
