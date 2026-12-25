use std::env;
use std::process::ExitCode;

use multiclock_rs::core::client::ApiClient;
use multiclock_rs::core::config::Config;
use multiclock_rs::core::model::format_duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        "multiclock {VERSION} - Multi-Clock time tracker CLI\n\n\
         Commands:\n  \
         list                                              List active timers\n  \
         start <client> <task> <rate> [--notes \"...\"]     Start a timer\n  \
         stop <timer_id>                                   Stop a timer\n  \
         pause <timer_id>                                  Pause a running timer\n  \
         resume <timer_id>                                 Resume a paused timer\n  \
         pause-all                                         Pause every running timer\n  \
         start-all | resume-all                            Resume every paused timer\n  \
         archive <timer_id>                                Archive a timer\n  \
         unarchive <timer_id>                              Restore an archived timer\n  \
         edit <timer_id> [--desc \"\"] [--notes \"\"] [--rate N]  Edit a timer\n  \
         log <client> <task> <rate> <mins> [--date YYYY-MM-DD] [--notes \"\"]\n  \
         summary --from YYYY-MM-DD --to YYYY-MM-DD [--group client|task|day]\n  \
         export --from YYYY-MM-DD --to YYYY-MM-DD [--client NAME]\n  \
         clients                                           List clients\n  \
         --doctor                                          Check configuration\n  \
         --version                                         Print version\n  \
         help                                              Show this help\n\n\
         Environment:\n  \
         MULTICLOCK_URL      Base URL (e.g. https://clock.example.com)\n  \
         MULTICLOCK_API_KEY  API key (required for mutations)"
    );
}

fn short_id(id: &str) -> &str {
    &id[..id.len().min(8)]
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn run_command(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        print_help();
        return Ok(());
    };

    match cmd {
        "help" | "--help" | "-h" => {
            print_help();
            return Ok(());
        }
        "--version" | "-V" | "version" => {
            println!("multiclock {VERSION}");
            return Ok(());
        }
        "--doctor" | "doctor" => {
            let cfg_res = Config::load_from_env_and_disk();
            match cfg_res {
                Ok(cfg) => {
                    println!(
                        "ok version={VERSION} url_configured=true api_key_configured={}",
                        cfg.api_key.is_some()
                    );
                    return Ok(());
                }
                Err(e) => {
                    println!("ok version={VERSION} url_configured=false reason={e}");
                    return Ok(());
                }
            }
        }
        _ => {}
    }

    let cfg = Config::load_from_env_and_disk()?;
    let client = ApiClient::new(cfg);
    let rest = &args[1..];

    match cmd {
        "list" | "ls" => {
            let as_json = rest.iter().any(|a| a == "--json");
            let timers = client.list_timers()?;
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string(&timers).map_err(|e| e.to_string())?
                );
                return Ok(());
            }
            if timers.is_empty() {
                println!("No active timers");
                return Ok(());
            }
            println!(
                "{:<10} {:<16} {:<28} {:<12} {}",
                "ID", "CLIENT", "TASK", "ELAPSED", "EARNED"
            );
            println!("{}", "-".repeat(76));
            for t in timers {
                println!(
                    "{:<10} {:<16} {:<28} {:<12} ${:.2}",
                    short_id(&t.timer_id),
                    truncate_str(&t.client_name, 16),
                    truncate_str(&t.task_description, 28),
                    format_duration(t.elapsed_seconds),
                    t.amount_so_far
                );
            }
        }
        "start" => {
            if rest.len() < 3 {
                return Err(
                    "Usage: multiclock start <client> <task> <rate> [--notes \"...\"]".to_string(),
                );
            }
            let rate: f64 = rest[2]
                .parse()
                .map_err(|_| format!("invalid rate '{}'", rest[2]))?;
            let mut notes = None;
            let mut i = 3;
            while i < rest.len() {
                if rest[i] == "--notes" && i + 1 < rest.len() {
                    notes = Some(rest[i + 1].as_str());
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let id = client.start_timer(&rest[0], &rest[1], rate, notes)?;
            println!("Started: {} {} ${:.0}/hr", short_id(&id), rest[0], rate);
        }
        "stop" => {
            let id = rest.first().ok_or("Usage: multiclock stop <timer_id>")?;
            let res = client.stop_timer(id)?;
            println!(
                "Stopped: {} | {} | ${:.2}",
                res.client_name, res.duration_formatted, res.amount_earned
            );
        }
        "pause" => {
            let id = rest.first().ok_or("Usage: multiclock pause <timer_id>")?;
            let full = client.pause_timer(id)?;
            println!("Paused: {}", short_id(&full));
        }
        "resume" => {
            let id = rest.first().ok_or("Usage: multiclock resume <timer_id>")?;
            let full = client.resume_timer(id)?;
            println!("Resumed: {}", short_id(&full));
        }
        "archive" => {
            let id = rest.first().ok_or("Usage: multiclock archive <timer_id>")?;
            let full = client.archive_timer(id)?;
            println!("Archived: {}", short_id(&full));
        }
        "unarchive" => {
            let id = rest
                .first()
                .ok_or("Usage: multiclock unarchive <timer_id>")?;
            let full = client.unarchive_timer(id)?;
            println!("Unarchived: {}", short_id(&full));
        }
        "pause-all" => {
            let val = client.pause_all()?;
            println!("{val}");
        }
        "resume-all" | "start-all" => {
            let val = client.resume_all()?;
            println!("{val}");
        }
        "edit" => {
            let id = rest.first().ok_or(
                "Usage: multiclock edit <timer_id> [--desc \"...\"] [--notes \"...\"] [--rate N]",
            )?;
            let mut desc = None;
            let mut notes = None;
            let mut rate = None;
            let mut i = 1;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--desc" if i + 1 < rest.len() => {
                        desc = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--notes" if i + 1 < rest.len() => {
                        notes = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--rate" if i + 1 < rest.len() => {
                        let parsed: f64 = rest[i + 1]
                            .parse()
                            .map_err(|_| format!("invalid rate '{}'", rest[i + 1]))?;
                        rate = Some(parsed);
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let full = client.edit_timer(id, desc, notes, rate)?;
            println!("Updated: {}", short_id(&full));
        }
        "log" => {
            if rest.len() < 4 {
                return Err(
                    "Usage: multiclock log <client> <task> <rate> <minutes> [--date YYYY-MM-DD] [--notes \"...\"]"
                        .to_string(),
                );
            }
            let rate: f64 = rest[2]
                .parse()
                .map_err(|_| format!("invalid rate '{}'", rest[2]))?;
            let mins: f64 = rest[3]
                .parse()
                .map_err(|_| format!("invalid minutes '{}'", rest[3]))?;
            let mut date = None;
            let mut notes = None;
            let mut i = 4;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--date" if i + 1 < rest.len() => {
                        date = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--notes" if i + 1 < rest.len() => {
                        notes = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let res = client.log_session(&rest[0], &rest[1], rate, mins, date, notes)?;
            println!(
                "Logged: {} | {}min | ${:.2} ({})",
                rest[0], rest[3], res.amount_earned, res.date
            );
        }
        "summary" => {
            let mut from = None;
            let mut to = None;
            let mut group = "client";
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--from" if i + 1 < rest.len() => {
                        from = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--to" if i + 1 < rest.len() => {
                        to = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--group" if i + 1 < rest.len() => {
                        group = rest[i + 1].as_str();
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let (Some(f), Some(t)) = (from, to) else {
                return Err(
                    "Usage: multiclock summary --from YYYY-MM-DD --to YYYY-MM-DD [--group client|task|day]"
                        .to_string(),
                );
            };
            let res = client.summary(f, t, group)?;
            println!(
                "{:<32} {:>8} {:>8} {:>10}",
                "GROUP", "SESSIONS", "HOURS", "AMOUNT"
            );
            println!("{}", "-".repeat(62));
            for row in res.breakdown {
                println!(
                    "{:<32} {:>8} {:>8.2}  ${:>7.2}",
                    truncate_str(&row.group, 32),
                    row.sessions,
                    row.hours,
                    row.amount
                );
            }
            println!("{}", "-".repeat(62));
            println!(
                "{:<32} {:>8} {:>8.2}  ${:>7.2}",
                "TOTAL", res.total_sessions, res.total_hours, res.total_earnings
            );
        }
        "export" => {
            let mut from = None;
            let mut to = None;
            let mut client_name = None;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--from" if i + 1 < rest.len() => {
                        from = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--to" if i + 1 < rest.len() => {
                        to = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    "--client" if i + 1 < rest.len() => {
                        client_name = Some(rest[i + 1].as_str());
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            let (Some(f), Some(t)) = (from, to) else {
                return Err(
                    "Usage: multiclock export --from YYYY-MM-DD --to YYYY-MM-DD [--client NAME]"
                        .to_string(),
                );
            };
            let res = client.export_csv(f, t, client_name)?;
            if let Some(msg) = res.message {
                println!("{msg}");
                return Ok(());
            }
            if let Some(csv) = res.csv {
                println!("{csv}");
            }
            eprintln!(
                "Exported {} sessions | {}h | ${}",
                res.count, res.total_hours, res.total_amount
            );
        }
        "clients" => {
            let clients = client.list_clients()?;
            if clients.is_empty() {
                println!("No clients");
                return Ok(());
            }
            println!("{:<24} {}", "CLIENT", "RATE");
            println!("{}", "-".repeat(34));
            for c in clients {
                println!(
                    "{:<24} ${:.0}/hr",
                    truncate_str(&c.name, 24),
                    c.default_hourly_rate.unwrap_or(0.0)
                );
            }
        }
        other => {
            print_help();
            return Err(format!("unknown command '{other}'"));
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run_command(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("Error: {msg}");
            ExitCode::from(1)
        }
    }
}
