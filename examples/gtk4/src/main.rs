use candela_example_support as _;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() {
    linux::run();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!(
        "The Candela GTK4 example is currently supported on Linux. See examples/gtk4/README.md for prerequisites."
    );
}
