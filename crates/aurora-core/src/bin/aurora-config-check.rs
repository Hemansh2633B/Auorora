//! Validate an untrusted settings proposal without starting a display or echoing its contents.
use std::io::{self, Read};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut text = String::new();
    if io::stdin().take(65537).read_to_string(&mut text).is_ok()
        && text.len() <= 65536
        && aurora_core::config::Config::parse(&text).is_ok()
    {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
