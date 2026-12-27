//! Gives the Windows program its icon and its description.

fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        let mut facts = winresource::WindowsResource::new();
        facts.set_icon("assets/icon.ico").set("ProductName", "Speeders").set("FileDescription", "Speeders");
        if let Err(problem) = facts.compile() {
            println!("cargo::warning=The program has no icon: {problem}");
        }
    }
}
