//! Build script: embed the MOBILIS brand icon into the Windows executable.
//!
//! Build scripts are compiled for the *host*, so `cfg(windows)` here means
//! "the host doing the build". The app itself is Windows-only; on any other
//! host there is no icon resource to produce and nothing to do.

#[cfg(windows)]
fn main() {
    const ICON: &str = "assets/branding/icon/mobilis.ico";

    if !std::path::Path::new(ICON).is_file() {
        panic!(
            "missing brand icon: {ICON} — the Windows executable needs \
             assets/branding/icon/mobilis.ico to embed its icon resource"
        );
    }
    println!("cargo:rerun-if-changed={ICON}");

    let mut resource = winres::WindowsResource::new();
    resource.set_icon(ICON);
    resource.compile().unwrap_or_else(|err| {
        panic!("could not embed {ICON} in the executable: {err}");
    });
}

#[cfg(not(windows))]
fn main() {}
