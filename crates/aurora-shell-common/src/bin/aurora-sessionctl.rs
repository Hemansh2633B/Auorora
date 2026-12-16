use aurora_shell_common::autostart::{discover, session};
use std::{env, io, process::ExitCode};
fn command() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let out =
        match args.as_slice() {
            ["autostart", "supervise"] => return session::run(),
            ["autostart", "list" | "validate"] => serde_json::to_value(discover()?)?,
            ["autostart", "inspect", id] => serde_json::to_value(
                discover()?
                    .into_iter()
                    .find(|e| e.id == *id)
                    .ok_or_else(|| io::Error::other("unknown ID"))?,
            )?,
            ["autostart", "status"] => serde_json::to_value(session::Report::read()?)?,
            ["autostart", "show-failures"] => serde_json::to_value(
                session::Report::read()?
                    .entries
                    .into_iter()
                    .filter(|(_, r)| {
                        !matches!(
                            r.state.as_str(),
                            "submitted"
                                | "job-submitted"
                                | "already-handled"
                                | "external-target"
                                | "hidden"
                                | "desktop-filtered"
                        )
                    })
                    .collect::<std::collections::BTreeMap<_, _>>(),
            )?,
            _ => return Err(io::Error::other(
                "usage: aurora-sessionctl autostart list|validate|inspect ID|status|show-failures",
            )),
        };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
fn main() -> ExitCode {
    match command() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aurora-sessionctl: {e}");
            ExitCode::FAILURE
        }
    }
}
