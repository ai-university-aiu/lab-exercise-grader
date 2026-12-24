<h1 align="center">Lab Exercise Grader</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Checks a learner's submitted files against a rubric of named competencies without running them, and signs the result.</strong></p>

---

## What it does

A rubric names skills (competencies) and, for each one, fixed yes-or-no checks on files. The program reads the submitted folder, never runs anything in it, records which competencies passed together with a content hash of the files, and signs the result with Ed25519. Anyone with the public key can verify it offline.

It is not a code autograder (use a tool such as Otter-Grader to run code), it does not issue formal credentials, and it does not prove who wrote the files.

## Build and use

```
cargo build --release

openssl genpkey -algorithm ed25519 -out private.key
openssl pkey -in private.key -pubout -out public.key

target/release/lab_exercise_grader list --rubric conformance/cases/data_splitting_pass/rubric.json
target/release/lab_exercise_grader grade --submission conformance/cases/data_splitting_pass/submission \
  --rubric conformance/cases/data_splitting_pass/rubric.json --key private.key --output result.json
target/release/lab_exercise_grader verify --result result.json --public_key public.key \
  --submission conformance/cases/data_splitting_pass/submission
```

`verify` also accepts `--rubric` and `--results` to recheck those hashes.

Exit codes: 0 everything passed (for `verify`: genuine and passed), 1 a competency failed or verification failed, 2 bad rubric, key, result file or command, 3 unreadable input or output, 4 internal error.

## A rubric

```json
{"schema_version": "1.0", "rubric_name": "data_splitting_exercise", "competencies": [
  {"competency_name": "data_splitting", "checks": [
    {"check_name": "seed_fixed", "kind": "text_contains", "path": "split.py", "text": "random_state=42"},
    {"check_name": "no_test_fitting", "kind": "text_absent", "path": "split.py", "text": "fit(test", "hidden": true}]},
  {"competency_name": "evaluation", "checks": [
    {"check_name": "accuracy_high_enough", "kind": "json_value", "source": "results", "path": "report.json",
     "pointer": "/metrics/accuracy", "operator": "at_least", "value": 0.8}]}]}
```

| Check kind | Passes when |
|---|---|
| `file_exists` / `file_absent` | the file is / is not there |
| `file_sha256` | the file's SHA-256 equals `sha256` |
| `text_contains` / `text_absent` | the file does / does not contain `text` (`text_absent` needs the file to exist) |
| `json_value` | the value at JSON Pointer `pointer` satisfies `operator`: `exists`, `equals`, `at_least`, `at_most` |

`source` is `submission` (default) or `results`, a folder **you** produce (for example reports from your own sandboxed run) and pass with `--results`. A learner's own report files can be invented, so take strong evidence from `results`. `hidden` checks show only their name and outcome; keep the rubric file private.

## Safety

Nothing is executed. Symbolic links are refused. Limits: 10,000 files and folders, 50 MiB a file, 200 MiB in total, 1 MiB per rubric, 2,000 checks. Repeated JSON keys and unknown rubric fields are refused. The private key must be a local file outside the submission.

## Cloud storage (optional, tested against emulators only)

`cargo build --release --features cloud_storage` adds `gs://`, `s3://` and `abfss://` locations, with each platform's standard credential settings.

| Platform | Tested against | Status |
|---|---|---|
| Local files | Linux | tested |
| Amazon S3 | moto 5.2.7 | emulator only |
| Azure Blob | Azurite 3.38.0 | emulator only, `abfss://container/path` form |
| Google Cloud Storage | fake-gcs-server 1.56.1 | read and list in an emulator only; **writing untested** |

No real cloud was contacted. `STORAGE_EMULATOR_HOST` is honoured only for this computer, because it skips credentials.

## Tests

`cargo test` runs 26 tests. `EMULATOR_TESTS=1 cargo test --all-features` runs 32, with emulators on ports 5001 (moto), 4443 (fake-gcs-server) and 10000 (Azurite). macOS and Windows are untested.

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v2.txt) | what the tool is and is not, and the prior-art record |
| [Specification](docs/2_Specification_v2.txt) | the requirements |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | the algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design |
| [Refinement](docs/5_Refinement_v2.txt) | test plan and risks |
| [Completion](docs/6_Completion_v2.txt) | honest status and coverage |
| [Demonstration](docs/7_Demonstration_v2.txt) | what was shown |
| [Paper](paper/lab_exercise_grader_paper_v1.txt) | the announcing paper |

JSON schemas are in [schemas](schemas). Licensed under Apache-2.0.
