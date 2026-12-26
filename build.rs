fn main() {
    // The icon of the Windows .exe
    #[cfg(windows)]
    {
        winresource::WindowsResource::new().set_icon("assets/icon.ico").compile().expect("icon");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
