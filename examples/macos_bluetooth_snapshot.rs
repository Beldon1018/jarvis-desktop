#[cfg(target_os = "macos")]
fn main() {
    for device in jarvis::bt::macos_snapshot() {
        println!("{} connected={} kind={:?} battery={:?} airpods={:#?}", device.name, device.connected, device.kind, device.battery, device.airpods);
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This diagnostic is macOS-only.");
}
