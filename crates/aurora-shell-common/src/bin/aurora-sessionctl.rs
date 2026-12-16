use aurora_shell_common::autostart::{discover, session};
use std::{env, io, process::ExitCode};
fn command() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let out =
        match args.as_slice() {
            ["autostart", "begin-login"] => return session::begin_login(),
            ["autostart", "supervise"] => return session::run(),
            ["autostart", "list" | "validate"] => serde_json::to_value(discover()?)?,
            ["autostart", "inspect", id] => {
                let entry = discover()?.into_iter().find(|e| e.id == *id).ok_or_else(|| io::Error::other("unknown ID"))?;
                let mut value=serde_json::to_value(entry)?;
                let current=session::Report::read().ok().and_then(|mut rep|rep.entries.remove(*id));
                value["this_login"] = serde_json::to_value(current)?;
                value
            }
            ["autostart", "skip", id] => {
                session::skip_pending(id)?;
                serde_json::json!({"skipped_by_aurora_this_login": true})
            }
            ["autostart", "add-installed", id] => {
                aurora_shell_common::autostart::add_installed(id)?;
                serde_json::json!({"saved":true})
            }
            ["autostart", op @ ("disable" | "enable" | "remove"), id] => {
                let e = discover()?
                    .into_iter()
                    .find(|e| e.id == *id)
                    .ok_or_else(|| io::Error::other("unknown ID"))?;
                if *op == "remove" {
                    e.remove()?
                } else if (*op == "enable") == (e.decision == "hidden") {
                    e.toggle()?
                }
                serde_json::json!({"saved":true})
            }
            ["autostart", "status"] => serde_json::to_value(session::Report::read()?)?,
            ["autostart", "show-failures"] => serde_json::to_value(
                session::Report::read()?
                    .entries
                    .into_iter()
                    .filter(|(_, r)| r.is_failure())
                    .collect::<std::collections::BTreeMap<_, _>>(),
            )?,
            _ => return Err(io::Error::other(
                "usage: aurora-sessionctl autostart list|validate|inspect ID|status|show-failures|skip ID|enable ID|disable ID|add-installed ID|remove ID",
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
