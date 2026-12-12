//! Embeds the Splice icon and version info into the Windows executable,
//! so Explorer, the taskbar and Alt+Tab show the rounded "Sc" logo.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/brand/splice.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/brand/splice.ico")
        .set("ProductName", "Splice")
        .set("FileDescription", "Splice — Video Editor by SwiftEdit")
        .set("CompanyName", "SwiftEdit")
        .set("LegalCopyright", "© SwiftEdit");
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed Windows icon: {e}");
    }
}
