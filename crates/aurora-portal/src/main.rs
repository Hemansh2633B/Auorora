fn main() -> Result<(), Box<dyn std::error::Error>> {
    aurora_portal::run(std::time::Duration::from_secs(300))
}
