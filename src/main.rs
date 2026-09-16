use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::process::ExitCode;

use nonce_gap_tracker::{analyze, read_records, GapReport};

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<u8, String> {
    let mut path = None;
    let mut address = None;
    let mut fail_on_gap = false;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--address" => address = Some(args.next().ok_or("--address needs a value")?),
            "--fail-on-gap" => fail_on_gap = true,
            "-h" | "--help" => {
                print_help();
                return Ok(0);
            }
            value if value.starts_with('-') && value != "-" => {
                return Err(format!("unknown flag: {value}"));
            }
            value => {
                if path.is_some() {
                    return Err("only one log path is accepted".to_string());
                }
                path = Some(value.to_string());
            }
        }
    }

    let path = path.ok_or("missing JSONL path")?;
    let address = address.ok_or("missing --address")?;
    let reader: Box<dyn BufRead> = if path == "-" {
        Box::new(BufReader::new(io::stdin()))
    } else {
        let file = File::open(&path).map_err(|err| format!("cannot open {path}: {err}"))?;
        Box::new(BufReader::new(file))
    };

    let records = read_records(reader).map_err(|err| err.to_string())?;
    let report = analyze(&records, &address);
    print_text(&report);

    if fail_on_gap && !report.is_contiguous() {
        Ok(3)
    } else {
        Ok(0)
    }
}

fn print_help() {
    println!("nonces <LOG> --address <0x...> [--fail-on-gap]");
    println!();
    println!("Read JSONL transactions and report missing nonces for one account.");
    println!("Use - as LOG to read from standard input.");
}

fn print_text(report: &GapReport) {
    println!("address: {}", report.address);
    match (report.min_nonce, report.max_nonce) {
        (Some(first), Some(last)) => println!("range: {first}..{last}"),
        _ => println!("range: empty"),
    }
    println!("unique nonces: {}", report.unique_count());
    println!("duplicates: {}", display_list(&report.duplicates));
    println!("gaps: {}", display_list(&report.missing));
}

fn display_list(values: &[u64]) -> String {
    if values.is_empty() {
        "none".to_string()
    } else {
        values.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")
    }
}
