# nonce-gap-tracker

A std-only Rust utility for checking whether one account's nonces form a contiguous sequence in a JSONL transaction log. The reader uses `BufReader`, so the log is processed line by line rather than loaded as one large string.

## Quick start

```sh
cargo run -- txs.jsonl --address 0xabc
```

Sample `txs.jsonl`:

```json
{"address":"0xabc","nonce":4}
{"address":"0xabc","nonce":5}
{"address":"0xabc","nonce":7}
{"address":"0xdef","nonce":1}
```

Sample output:

```text
address: 0xabc
range: 4..7
unique nonces: 3
duplicates: none
gaps: 6
```

## Flags

| Flag | Argument | Default | Purpose |
| --- | --- | --- | --- |
| `--address` | `0x...` | required | Account to inspect; matching is case-insensitive. |
| `--fail-on-gap` | none | off | Exit with code 3 when a gap or duplicate exists. |
| `-h`, `--help` | none | off | Print usage and exit. |

The positional argument is the JSONL path. Use `-` to read from standard input.

## Record format

Each non-blank line should be a JSON object with two fields:

- `address`: a hex string beginning with `0x`.
- `nonce`: a decimal number or a quoted `0x` hex value.

Malformed records stop the run and include the source line number in the error.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Report completed. With `--fail-on-gap`, no gap or duplicate was found. |
| `2` | Usage, input, or parse error. |
| `3` | `--fail-on-gap` found a gap or duplicate. |

## Tests

```sh
cargo test
```

The suite covers decimal and hex nonces, address normalization, gap detection, duplicate counting, empty logs, and blank-line handling.
