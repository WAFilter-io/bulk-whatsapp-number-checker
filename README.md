# Bulk WhatsApp Number Checker: filter a CSV by who is on WhatsApp

Give it a CSV of phone numbers. It tells you which ones are on WhatsApp and writes a clean list. There is a version in **Python** and one in **Rust**, and both use the [WAFILTER](https://wafilter.io/?utm_source=github&utm_medium=readme&utm_campaign=bulk-checker) API.

- Splits long lists into parts of 1,000 by itself
- Removes repeated numbers before you pay for them
- Asks you before it spends anything
- Sends no message to anyone, and needs no QR code

**[Get an API key](https://wafilter.io/api-keys?utm_source=github&utm_medium=readme&utm_campaign=bulk-checker)** (new accounts start with 100 free checks) · [Do it in the browser](https://wafilter.io/bulk-whatsapp-checker) · [Prices](https://wafilter.io/pricing)

## Python

Needs Python 3.10 or newer.

```bash
git clone https://github.com/WAFilter-io/bulk-whatsapp-number-checker
cd bulk-whatsapp-number-checker
pip install -r python/requirements.txt
export WAFILTER_KEY=sk_live_your_key

python python/bulk_check.py examples/leads.csv --only-whatsapp
```

```text
4 different numbers in 1 part(s), at most $0.008
Balance: $73.419
Start? [y/N] y
Part 1 of 1
  task tsk_8f21c0: 4 numbers, at most $0.008
  0 of 4 done
  on WhatsApp 3, not 1, unclear 0, cost $0.008
Wrote 3 rows to results.csv
```

It finds the phone column by itself. If it picks the wrong one, name it with `--column`.

## Rust

```bash
cd rust
cargo run --release -- ../examples/leads.csv --column phone --only-whatsapp
```

`cargo build --release` makes one program, `wa-bulk`, that you can copy to a server.

## Options

| Option | What it does |
|---|---|
| `--column phone` | The phone column. Rust uses `phone` when you leave it out |
| `--country-code 44` | Added to numbers that have no country code |
| `--service ws_full` | Also finds business accounts and public photos |
| `--only-whatsapp` | Writes only the numbers on WhatsApp |
| `-o clean.csv` | The file to write. The default is `results.csv` |
| `--every 30` | Seconds between progress checks |
| `--yes` | Does not ask before spending, for cron jobs |

On Windows PowerShell, set the key with `$env:WAFILTER_KEY = "sk_live_your_key"`.

## The results

| Column | Example |
|---|---|
| `number` | `+12135550164` |
| `country` | `United States` |
| `result` | `On WhatsApp`, `Not on WhatsApp` or `Unclear` |
| `business` | `true` or `false`, with `ws_full` |
| `public_photo` | `true` or `false`, with `ws_full` |
| `service` | `WS Valid` |
| `checked_at` | `2026-12-27T21:18:35.854Z` |
| `cached` | `true` when the answer came from the cache |
| `photo_link` | A link to the photo, with `ws_full` |

## Excel files

The API reads Excel files too. This uploads one file of up to 1,000 numbers and downloads the results:

```bash
bash curl/upload-file.sh leads.xlsx > results.csv
```

## What it costs

| Numbers | On WhatsApp or not (`ws_valid`) | With business and photo (`ws_full`) |
|---|---|---|
| 1,000 | $2 | $8 |
| 10,000 | $20 | $80 |
| 50,000 | $100 | $400 |

Prices are from December 2026. See the [current prices](https://wafilter.io/pricing). Unclear numbers are free.

## Questions

### How do I check WhatsApp numbers in bulk?

Put the numbers in a CSV, set your API key and run one command. To do it without code, upload the file on the [bulk WhatsApp checker](https://wafilter.io/bulk-whatsapp-checker) page. This guide explains [each step with Excel and CSV](https://wafilter.io/blog/check-whatsapp-numbers-in-bulk).

### Is there a free bulk WhatsApp number checker?

The code here is free and open source. The checks use WAFILTER credit, and a new account has 100 free checks. Without an account, you can try a few numbers on the [free WhatsApp checker](https://wafilter.io/free-whatsapp-checker).

### What if the program stops in the middle?

The parts that finished are already in your output file. Each part prints a task id, and you can download its results again for free:

```bash
curl "https://wafilter.io/api/v1/bulk-tasks/TASK_ID/results.csv" -H "X-API-Key: $WAFILTER_KEY" -o part.csv
```

Running the whole file again starts new, paid checks.

### Will this stop my account from being blocked?

Nobody can promise that. A clean list means fewer messages to numbers that do not exist. Only message people who agreed to hear from you.

### Is checking a phone list legal?

Phone numbers are personal data in many countries. Check lists you have the right to use, and follow the rules where you and your contacts live.

## More from WAFILTER

- [whatsapp-number-checker-api](https://github.com/WAFilter-io/whatsapp-number-checker-api): API examples in Python, Rust, Node.js, Go and cURL
- [whatsapp-number-checker-mcp](https://github.com/WAFilter-io/whatsapp-number-checker-mcp): check numbers from Claude, Cursor and VS Code
- Bulk checker page: [English](https://wafilter.io/bulk-whatsapp-checker), [Español](https://wafilter.io/es/verificador-de-whatsapp-masivo), [Português](https://wafilter.io/pt/validador-de-whatsapp-em-massa), [Indonesia](https://wafilter.io/id/cek-nomor-wa-massal)

## License

[MIT](LICENSE). Made by the team of [WAFILTER](https://wafilter.io/?utm_source=github&utm_medium=readme&utm_campaign=bulk-checker). WAFILTER is not affiliated with WhatsApp or Meta.
