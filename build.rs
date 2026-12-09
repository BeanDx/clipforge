// Puts the app icon and name into the exe: Explorer, Task Manager, shortcuts and taskbar pins show them
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico");
        // Task Manager and the file properties show these
        r.set("ProductName", "FragLight");
        r.set("FileDescription", "FragLight");
        r.compile().expect("app icon resource");
    }
}
