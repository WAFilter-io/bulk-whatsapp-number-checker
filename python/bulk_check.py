"""Check a CSV or text file of phone numbers on WhatsApp, of any length.

Finds the phone column, splits the list into parts of 1,000, waits for each part
and writes one CSV with the results.

Usage:
    python bulk_check.py leads.csv
    python bulk_check.py leads.csv --column phone --country-code 1 --only-whatsapp
"""
import argparse
import csv
import io
import os
import re
import sys
import time

import requests

API = os.environ.get("WAFILTER_URL", "https://wafilter.io/api/v1")
PART = 1000  # most numbers in one list
# Dollars for one number, December 2026. See https://wafilter.io/pricing
PRICE = {"ws_valid": 0.002, "ws_full": 0.008}

session = requests.Session()


def call(method: str, path: str, **more) -> requests.Response:
    """Sends a request. Waits and tries again on 429 and 503, which charge nothing."""
    for turn in range(6):
        res = session.request(method, API + path, timeout=120, **more)
        if res.status_code not in (429, 503) or turn == 5:
            break
        time.sleep(int(res.headers.get("Retry-After", 2**turn)))
    if not res.ok:
        try:
            body = res.json()
            reason = f"{body['code']}: {body['msg']}"
        except (ValueError, KeyError):
            reason = f"HTTP {res.status_code}"
        sys.exit(f"The API said no. {reason}")
    return res


def looks_like_phone(text: str) -> bool:
    return bool(re.fullmatch(r"[+\d\s().\-/]+", text)) and 8 <= len(re.sub(r"\D", "", text)) <= 15


def read_numbers(path: str, column: str | None) -> list[str]:
    with open(path, newline="", encoding="utf-8-sig") as f:
        text = f.read()
    try:
        dialect = csv.Sniffer().sniff(text[:5000], delimiters=",;\t|")
    except csv.Error:
        dialect = csv.excel
    rows = [r for r in csv.reader(io.StringIO(text), dialect) if r]
    if not rows:
        sys.exit("This file is empty")
    if column:
        if column not in rows[0]:
            sys.exit(f"There is no column {column}. The file has: {', '.join(rows[0])}")
        at = rows[0].index(column)
        rows = rows[1:]
    else:
        width = max(len(r) for r in rows)
        score = [sum(looks_like_phone(r[i].strip()) for r in rows[:500] if i < len(r)) for i in range(width)]
        at = score.index(max(score))
    cells = (r[at].strip() for r in rows if at < len(r))
    return list(dict.fromkeys(c for c in cells if looks_like_phone(c)))


def check_part(numbers: list[str], service: str, code: str | None, every: float) -> list[dict]:
    body = {"service_type": service + "_batch", "identifiers": numbers}
    if code is not None:
        body["country_code"] = code
    task = call("POST", "/bulk-tasks", json=body).json()["data"]
    # With this id you can always download the results again.
    print(f"  task {task['task_id']}: {task['total']} numbers, at most ${task['highest_cost']}")
    while True:
        state = call("GET", f"/bulk-tasks/{task['task_id']}").json()["data"]
        if state["status"] == "done":
            break
        if state["status"] in ("failed", "stopped"):
            sys.exit(f"  This list {state['status']}. {state.get('note', '')}")
        print(f"  {state['done']} of {state['total']} done")
        time.sleep(every)
    print(f"  on WhatsApp {state['on_whatsapp']}, not {state['not_on_whatsapp']}, unclear {state['unclear']}, cost ${state['cost']}")
    res = call("GET", f"/bulk-tasks/{task['task_id']}/results.csv")
    return list(csv.DictReader(io.StringIO(res.content.decode("utf-8-sig"))))


def main() -> None:
    p = argparse.ArgumentParser(description="Bulk WhatsApp number checker for CSV files")
    p.add_argument("file")
    p.add_argument("-o", "--output", default="results.csv")
    p.add_argument("--column", help="name of the phone column, found by itself when you leave it out")
    p.add_argument("--country-code", help="digits for numbers without a country code, such as 1 or 44")
    p.add_argument("--service", choices=PRICE, default="ws_valid")
    p.add_argument("--only-whatsapp", action="store_true", help="write only the numbers on WhatsApp")
    p.add_argument("--yes", action="store_true", help="do not ask before spending")
    p.add_argument("--every", type=float, default=30, help="seconds between progress checks")
    a = p.parse_args()

    key = os.environ.get("WAFILTER_KEY")
    if not key:
        sys.exit("Set WAFILTER_KEY first. Create a key on https://wafilter.io/api-keys")
    session.headers["X-API-Key"] = key

    numbers = read_numbers(a.file, a.column)
    if not numbers:
        sys.exit("There are no phone numbers we can read in this file")
    parts = [numbers[i : i + PART] for i in range(0, len(numbers), PART)]
    print(f"{len(numbers)} different numbers in {len(parts)} part(s), at most ${len(numbers) * PRICE[a.service]:.3f}")
    print(f"Balance: ${call('GET', '/balance').json()['data']['balance']}")
    if not a.yes and input("Start? [y/N] ").strip().lower() != "y":
        sys.exit("Nothing was checked")

    kept, writer = 0, None
    with open(a.output, "w", newline="", encoding="utf-8") as f:
        for i, part in enumerate(parts, 1):
            print(f"Part {i} of {len(parts)}")
            for row in check_part(part, a.service, a.country_code, a.every):
                if a.only_whatsapp and row["result"] != "On WhatsApp":
                    continue
                if writer is None:
                    writer = csv.DictWriter(f, row.keys())
                    writer.writeheader()
                writer.writerow(row)
                kept += 1
            f.flush()  # what is paid for stays on disk, even if a later part stops
    print(f"Wrote {kept} rows to {a.output}")


if __name__ == "__main__":
    main()
