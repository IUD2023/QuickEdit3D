//! Windows: put the program icon and version details into quickedit3d.exe, so Explorer, the
//! taskbar and shortcuts show them.

fn main() {
    println!("cargo:rerun-if-changed=icons/quickedit3d.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/quickedit3d.ico")
            .set("ProductName", "QuickEdit3D")
            .set("FileDescription", "QuickEdit3D")
            .set("LegalCopyright", "QuickEdit3D contributors");
        if let Err(e) = res.compile() {
            // a missing resource compiler only costs the icon, not the build
            println!("cargo:warning=no program icon: {e}");
        }
    }
}
