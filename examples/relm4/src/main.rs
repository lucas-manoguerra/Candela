#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() {
    linux::run();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!(
        "The Candela Relm4 example is currently supported on Linux. See examples/relm4/README.md for prerequisites."
    );
}
