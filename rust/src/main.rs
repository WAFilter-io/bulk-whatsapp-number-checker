//! Bulk WhatsApp number checker for the command line.
//!
//! Reads one column of a CSV file, sends the numbers in parts of 1,000, waits,
//! and writes one CSV with the results.
use clap::Parser;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet, env, error::Error, fs, io::Write, path::PathBuf, thread::sleep,
    time::Duration,
};

type Res<T> = Result<T, Box<dyn Error>>;
/// Most numbers in one list.
const PART: usize = 1000;

#[derive(Parser)]
#[command(about = "Check a CSV of phone numbers on WhatsApp")]
struct Args {
    /// CSV file with a header row
    file: PathBuf,
    /// Name of the phone column
    #[arg(long, default_value = "phone")]
    column: String,
    #[arg(short, long, default_value = "results.csv")]
    output: PathBuf,
    /// ws_valid or ws_full
    #[arg(long, default_value = "ws_valid", value_parser = ["ws_valid", "ws_full"])]
    service: String,
    /// Digits for numbers without a country code, such as 1 or 44
    #[arg(long)]
    country_code: Option<String>,
    /// Write only the numbers on WhatsApp
    #[arg(long)]
    only_whatsapp: bool,
    /// Do not ask before spending
    #[arg(long)]
    yes: bool,
    /// Seconds between progress checks
    #[arg(long, default_value_t = 30)]
    every: u64,
}

#[derive(Deserialize)]
struct Envelope {
    code: u32,
    msg: String,
    data: Value,
}

#[derive(Deserialize)]
struct Started {
    task_id: String,
    total: usize,
    highest_cost: String,
}

#[derive(Deserialize)]
struct Progress {
    status: String,
    total: usize,
    done: usize,
    on_whatsapp: usize,
    not_on_whatsapp: usize,
    unclear: usize,
    cost: String,
    note: Option<String>,
}

struct Api {
    agent: ureq::Agent,
    url: String,
    key: String,
}

impl Api {
    /// Sends a request. Waits and tries again on 429 and 503, which charge nothing.
    fn text(&self, path: &str, body: Option<&Value>) -> Res<(u16, String)> {
        let url = format!("{}{path}", self.url);
        for turn in 0.. {
            let mut res = match body {
                Some(b) => self.agent.post(&url).header("X-API-Key", &self.key).send_json(b)?,
                None => self.agent.get(&url).header("X-API-Key", &self.key).call()?,
            };
            let status = res.status().as_u16();
            if matches!(status, 429 | 503) && turn < 5 {
                let told = res.headers().get("retry-after");
                let wait = told.and_then(|v| v.to_str().ok()?.parse().ok());
                sleep(Duration::from_secs(wait.unwrap_or(1 << turn)));
                continue;
            }
            return Ok((status, res.body_mut().read_to_string()?));
        }
        unreachable!()
    }

    fn data(&self, path: &str, body: Option<&Value>) -> Res<Value> {
        let answer: Envelope = serde_json::from_str(&self.text(path, body)?.1)?;
        if answer.code != 0 {
            return Err(format!("{}: {}", answer.code, answer.msg).into());
        }
        Ok(answer.data)
    }
}

/// The different numbers of one column, in the order of the file.
fn read_numbers(args: &Args) -> Res<Vec<String>> {
    let text = fs::read_to_string(&args.file)?;
    let mut file = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let at = file
        .headers()?
        .iter()
        .position(|h| h == args.column)
        .ok_or_else(|| format!("There is no column {}", args.column))?;
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    for row in file.records() {
        let row = row?;
        let number = row.get(at).unwrap_or("").trim();
        if !number.is_empty() && seen.insert(number.to_string()) {
            out.push(number.to_string());
        }
    }
    Ok(out)
}

/// Checks one part and returns its results as CSV text.
fn check_part(api: &Api, args: &Args, numbers: &[String]) -> Res<String> {
    let mut body = json!({ "service_type": format!("{}_batch", args.service), "identifiers": numbers });
    if let Some(code) = &args.country_code {
        body["country_code"] = json!(code);
    }
    let task: Started = serde_json::from_value(api.data("/bulk-tasks", Some(&body))?)?;
    // With this id you can always download the results again.
    println!("  task {}: {} numbers, at most ${}", task.task_id, task.total, task.highest_cost);
    let path = format!("/bulk-tasks/{}", task.task_id);
    loop {
        let p: Progress = serde_json::from_value(api.data(&path, None)?)?;
        match p.status.as_str() {
            "done" => {
                println!(
                    "  on WhatsApp {}, not {}, unclear {}, cost ${}",
                    p.on_whatsapp, p.not_on_whatsapp, p.unclear, p.cost
                );
                break;
            }
            "failed" | "stopped" => {
                return Err(format!("This list {}. {}", p.status, p.note.unwrap_or_default()).into())
            }
            _ => println!("  {} of {} done", p.done, p.total),
        }
        sleep(Duration::from_secs(args.every));
    }
    match api.text(&format!("{path}/results.csv"), None)? {
        (200, csv) => Ok(csv),
        (status, _) => Err(format!("The results did not download: HTTP {status}").into()),
    }
}

fn main() -> Res<()> {
    let args = Args::parse();
    let api = Api {
        agent: ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .into(),
        url: env::var("WAFILTER_URL").unwrap_or_else(|_| "https://wafilter.io/api/v1".into()),
        key: env::var("WAFILTER_KEY")
            .map_err(|_| "Set WAFILTER_KEY first. Create a key on https://wafilter.io/api-keys")?,
    };

    let numbers = read_numbers(&args)?;
    if numbers.is_empty() {
        return Err("There are no phone numbers in this column".into());
    }
    let parts = numbers.len().div_ceil(PART);
    println!("{} different numbers in {parts} part(s)", numbers.len());
    println!("Balance: ${}", api.data("/balance", None)?["balance"].as_str().unwrap_or("?"));
    if !args.yes {
        print!("Prices are on https://wafilter.io/pricing. Start? [y/N] ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        if line.trim().to_lowercase() != "y" {
            println!("Nothing was checked");
            return Ok(());
        }
    }

    let (mut out, mut kept, mut started) = (csv::Writer::from_path(&args.output)?, 0, false);
    for (i, part) in numbers.chunks(PART).enumerate() {
        println!("Part {} of {parts}", i + 1);
        let text = check_part(&api, &args, part)?;
        let mut rows = csv::Reader::from_reader(text.trim_start_matches('\u{feff}').as_bytes());
        let head = rows.headers()?.clone();
        let result = head.iter().position(|h| h == "result").ok_or("The results have no result column")?;
        if !started {
            out.write_record(&head)?;
            started = true;
        }
        for row in rows.records() {
            let row = row?;
            if !args.only_whatsapp || row.get(result) == Some("On WhatsApp") {
                out.write_record(&row)?;
                kept += 1;
            }
        }
        out.flush()?; // what is paid for stays on disk, even if a later part stops
    }
    println!("Wrote {kept} rows to {}", args.output.display());
    Ok(())
}
