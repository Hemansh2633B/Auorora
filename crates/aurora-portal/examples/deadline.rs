//! Test-only constructor; not shipped or selectable by a caller of the backend.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    aurora_portal::run(std::time::Duration::from_secs(2))
}
