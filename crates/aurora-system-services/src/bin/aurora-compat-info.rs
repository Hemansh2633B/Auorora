//! Read-only and no service activation. Null/absent is not a negative permission.
fn main() {
    println!(
        "{}",
        gio::glib::MainContext::default().block_on(aurora_system_services::capabilities::observe())
    );
}
