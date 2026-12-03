fn main() {
    // GPUI takes the window icon from resource 1 of the executable.
    #[cfg(target_os = "windows")]
    winresource::WindowsResource::new()
        .set_icon_with_id("icons/icon.ico", "1")
        .set("ProductName", "agentsweep")
        .set("FileDescription", "agentsweep")
        .compile()
        .expect("cannot embed Windows resources");
}
