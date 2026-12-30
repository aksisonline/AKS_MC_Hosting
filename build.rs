fn main() {
    // The icon of the Windows .exe
    #[cfg(windows)]
    {
        winresource::WindowsResource::new().set_icon(if std::env::var_os("CARGO_FEATURE_BANDITS").is_some() { "assets/bandits/icon.ico" } else { "assets/icon.ico" }).compile().expect("icon");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/bandits/icon.ico");
}
