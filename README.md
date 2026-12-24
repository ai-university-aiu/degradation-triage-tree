<h1 align="center">Degradation Triage Tree</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Applies visible, ordered rules to recorded facts about a degraded model and names the likely cause, the rule that fired, and the next step.</strong></p>

---

## What it does

A machine learning model that has become worse can have very different problems: the data is prepared differently in live use (training-serving skew), the inputs have changed (data drift), the right answers have changed (concept drift), the model is learning from its own decisions (a feedback loop), or it is simply old. Each needs a different fix.

You record what you know in a small JSON file. `degradation_triage_tree` applies an ordered rules file that your team can read and edit, and answers with one of four verdicts: `single_cause`, `ambiguous`, `incomplete`, or `no_cause_found`. A missing or too old fact is **unknown**, never false.

It does not measure drift, read data or models, or prove any cause. It organises facts that other tools or people recorded.

## Quick start

```
cargo build --release
target/release/degradation_triage_tree evaluate \
  --facts conformance/cases/case_behaviour_shift/facts.json \
  --rules default_rules/default_rules.json \
  --as_of 2026-12-24T00:00:00Z --format text
```

```
verdict: single_cause
...
cause 1: concept_drift from rule label_relationship_shifted at standing 3, facts label_relationship_shift_flag
next step: Collect recent right answers, measure the error on them, and plan retraining on data from after the change.
cause 2: data_drift from rule input_distribution_shifted at standing 4, facts input_shift_flag, schema_changed
next step: Find which inputs moved and why, then decide whether to retrain on recent data.
```

A facts file looks like this:

```json
{"schema_version": "1", "model_name": "loan_model", "facts": {
  "schema_changed": {"value": false, "observed_at": "2026-12-23T09:00:00Z", "source": "column check"}
}}
```

Standard fact names: `code_changed`, `schema_changed`, `input_shift_flag`, `label_relationship_shift_flag`, `golden_set_ok`, `retrain_age_days`, `model_influenced_share_previous`, `model_influenced_share_current`. Teams may add their own.

## Commands

| Command | Purpose |
|---|---|
| `evaluate --facts F --rules R` | write the report |
| `explain --facts F --rules R --rule_id NAME` | show every part of one rule with its truth value and facts |
| `validate_rules --rules R` | list every problem in a rules file and give its hash |

Options: `--format json|text`, `--as_of TIME`, `--out LOCATION`, `--expected_rules_hash HASH`.

Exit codes: 0 success (for `evaluate`, a single cause), 1 a finding or failed gate, 2 configuration or schema error, 3 unreadable input or location, 4 internal error.

Inputs are limited to 1 MiB, repeated JSON keys are refused, conditions nest at most 32 deep, and unsafe characters are escaped in all output.

## Cloud storage (optional)

The default build handles local files only and has no cloud code. Build with `--features google_cloud`, `amazon_web_services`, or `microsoft_azure` (or `--all-features`) to use `gs://`, `s3://`, and `abfss://` locations.

| Platform | Tested against | Not tested |
|---|---|---|
| Local files | Linux | macOS, Windows |
| Amazon S3 | moto emulator, read and write | real service |
| Azure Blob Storage | Azurite emulator, read and write, short address form | real service, long address form (in-memory only) |
| Google Cloud Storage | fake-gcs-server emulator, read only; storage-testbench, bytes arrive but the program reports exit 3 | real service; no write confirmed by the program |

No cloud platform is claimed as supported. To run the emulator tests, start the emulators yourself on 127.0.0.1 ports 5001, 4443, 10000, and 9000, then run `EMULATOR_TESTS=1 cargo test --all-features`. The variable `STORAGE_EMULATOR_HOST` is for local emulators only.

## Status

Version 0.1.0. `cargo test`: 47 passing. `EMULATOR_TESTS=1 cargo test --all-features`: 53 passing. `cargo clippy --all-targets --all-features`: no warnings. No release has been made. Libraries for other languages are not built.

The default rules are a judgment call that your team should review.

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v2.txt) | what the tool is and is not, and the prior-art record |
| [Specification](docs/2_Specification_v2.txt) | requirements and file formats |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v2.txt) | the Rust design |
| [Refinement](docs/5_Refinement_v2.txt) | tests and defects found |
| [Completion](docs/6_Completion_v2.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v2.txt) | how the tool is shown |
| [Paper](paper/degradation_triage_tree_paper_v1.txt) | the announcing paper |

The family rules are in [CONSTITUTION.md](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
