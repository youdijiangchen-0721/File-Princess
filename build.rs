fn main() -> std::io::Result<()> {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let title = env!("CARGO_PKG_DESCRIPTION");
        winresource::WindowsResource::new()
            .set("ProductName", title)
            .set("FileDescription", title)
            .set("CompanyName", env!("CARGO_PKG_AUTHORS"))
            .set("OriginalFilename", "File Princess.exe")
            .compile()?;
    }
    Ok(())
}
