//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/obar.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "Obar")
        .set("FileDescription", "Obar")
        .set("CompanyName", "Obar")
        .set("OriginalFilename", "obar.exe")
        .set("InternalName", "obar")
        .set("LegalCopyright", "Based on Smooth, Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
