# conversion-equivalence-gate

Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)

Fails a build when a converted model (quantized, pruned, or exported to another format) changes more answers, or moves its numbers further, than a written budget allows, **overall or in any slice**.

It reads prediction files. It never loads or runs a model, so any runtime will do.

A converted model can agree with the original on 99 percent of examples and still change the answer for a third of one small region. The overall figure hides it; a slice limit does not.

## Install

```sh
cargo install --git https://github.com/ai-university-aiu/conversion-equivalence-gate
```

## Try it

From a checkout:

```sh
cargo run -q -- compare --original conformance/inputs/region_original.csv \
  --converted conformance/inputs/region_converted.csv \
  --budget conformance/inputs/slice_budget.json
```

```text
verdict: over_budget
overall: count 100, flipped 1, flip_rate 0.01, flip_rate_upper_bound 0.046559811453538755
region=north: count 97, flipped 0, flip_rate 0, flip_rate_upper_bound 0.030411804036931098
region=south: count 3, flipped 1, flip_rate 0.3333333333333333, flip_rate_upper_bound 0.8646496378284161
finding: limit_exceeded region=south flip_rate 0.3333333333333333 limit 0.02
```

(Two warnings about missing labels and missing numeric outputs follow.) With `overall_budget.json`, which has the same 0.02 limit but no slices, the same files pass.

## Commands

| Command | What it does |
| --- | --- |
| `compare --original F --converted F --budget F [--labels F] [--format text\|json] [--output F]` | Gate against the budget |
| `slices --original F --converted F --slice_column NAME [--labels F] [--format ...] [--output F]` | Report flips per slice; gates nothing (but a non-finite score still exits 1) |
| `check_schema --budget F [--format ...]` | Check a budget file |

Exit codes: `0` within budget, `1` finding, `2` configuration or schema error, `3` unreadable input or unwritable output, `4` internal error.

## Files

Prediction files are CSV with an `id` column and **one** of:

* `predicted_label`
* `score` (two-way model)
* `score_NAME`, one column per class (matched by name between files)

Every other column is an attribute; slice columns are read from the original file. The labels file has columns `id,label`. All files must hold the same identifiers.

## Budget

```json
{
  "maximum_flip_rate": 0.02,
  "maximum_slice_flip_rate": 0.02,
  "slice_columns": ["region"],
  "minimum_slice_count": 30,
  "sample_is_sealed": true
}
```

| Key | Meaning |
| --- | --- |
| `maximum_flip_rate`, `maximum_slice_flip_rate` | Share of answers that changed |
| `maximum_negative_flip_rate`, `maximum_slice_negative_flip_rate` | Share that was right and became wrong (needs labels) |
| `maximum_absolute_difference` | Largest difference between any two scores (needs scores) |
| `slice_columns` | Columns that define slices |
| `minimum_slice_count` (30), `small_slice_action` (`fail` or `warn`) | A group under a rate limit and smaller than this never passes silently |
| `confidence_level` | Adds an exact one-sided (Clopper-Pearson) upper bound to each flip rate; reported, not gated |
| `tie_rule` (`first_column`, `last_column`, `tie_is_flip`) | Equal top scores |
| `decision_threshold` (0.5), `positive_label` (`1`), `negative_label` (`0`) | For the single `score` form |
| `sample_is_sealed` | When not `true`, a warning is printed |

Schemas are in `schemas/`.

## What it does not do

It does not gate **accuracy loss**. [prediction-diff](https://github.com/Kushrishi/prediction-diff) already does that well, per group and with confidence intervals; use it beside this tool. This tool covers only what a search on 2026-12-24 found no free command line for: limits on changed answers per slice and on numeric movement. It also does not convert or run models, search for unnamed subgroups, or measure drift, calibration or fairness.

## Cloud storage

The default build reads and writes local files only. Build with `--features cloud_storage` for `gs://`, `s3://` and `abfss://container@account.dfs.core.windows.net/` locations, using each platform's standard environment variables. `STORAGE_EMULATOR_HOST` is for local test emulators only.

| Platform | Read | Write |
| --- | --- | --- |
| Local files | tested | tested |
| Amazon S3 | tested against moto only | tested against moto only |
| Azure Blob | tested against Azurite only | tested against Azurite only |
| Google Cloud Storage | tested against fake-gcs-server only | **untested** |

No real cloud was contacted, so no cloud platform is claimed as supported.

## Tests

```sh
cargo test
cargo test --all-features
EMULATOR_TESTS=1 cargo test --all-features   # with the three emulators running on localhost
```

Without `EMULATOR_TESTS=1` the three emulator tests skip themselves and still report as passed.

## Documents

The design documents are in [`docs/`](docs/), the paper in [`paper/`](paper/).

Licence: Apache-2.0.
