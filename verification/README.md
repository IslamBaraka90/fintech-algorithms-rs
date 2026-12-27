# How compatibility is tested

Run `cargo test --locked -p tfb-verification` from the repository root. The original Phase 1 harness covers 87 synthetic cases across 16 topics. Each subsequent test target names the crate it exercises. See [the full catalog](../docs/ALGORITHMS.md) for individual case counts. Each JSON Lines record stores the case name, ordered entry arguments and full expected result. The Rust tests require no network services, JavaScript, Python, or external data after Cargo dependencies are available.

## Phase 2 reference checks

Each port uses the full results of the local TypeScript catalog entry point on synthetic topic data and additional boundary cases. The initial capture also compared these with the Python entry point (relative or absolute numeric tolerance 1e-10). When an input intentionally fails, the case checks rejection. The TypeScript npm 0.13.4 archive was also compared for D06, D08, D02 and D00. The D40 topics use the local catalog and its datasets. All runtime code and tests here are Rust. Array order, object keys, classification and readiness are checked as well as numbers. These checks establish compatibility on the named vectors, supplemented by independent Rust tests.

## Phase 1 provenance

The oracle is [fintech-algorithms 0.13.4](https://www.npmjs.com/package/fintech-algorithms/v/0.13.4), distributed under MIT by The Fintech Builder. Its [package archive](https://registry.npmjs.org/fintech-algorithms/-/fintech-algorithms-0.13.4.tgz) had SHA-256 `555cc6df1634f8c244a529deebf399e6f63e3e19692f8f52294b939c6df8e013`. The upstream project is [Fintech-Algorithms-Library](https://github.com/IslamBaraka90/Fintech-Algorithms-Library). The release archive pins the reference precisely.

For the initial port we executed the published entry and the local TypeScript source separately on each argument list. We compared the full serialized outputs before capturing the fixtures. The selected TypeScript suite passed 18 tests. The 16 original Python topic suites passed 122 tests. These are separate checks of the sources, in addition to Rust tests.

The Python implementations were also run against the same arguments. Adapters mapped parameter names, configuration objects, dataclass field casing and absent optional fields. One rejected event with an invalid size had a different explanation in Python, repeated in history and audit at zero-based index 20. The decision agreed. The Rust report uses the published TypeScript wording.

## Reproduction and review

1. Read a line from `vectors/<topic-id>.jsonl`. Resolve the topic's path from the [catalog](../docs/ALGORITHMS.md) by taking the article path without the leading or trailing slash.
2. To refresh externally, run the pinned package's `dist/<path>/index.js` export `run` with that line's positional `args`. For D01-F04-A05 also call `leakageAudit` with those arguments and keep both the snapshot and the audit. Review any changed values before replacing a vector.
3. The Rust harness reassembles columns for true range, ATR and bands, and wraps RSI in the original named field. It compares every key, array length, position, string, boolean and null. Integer outputs must agree exactly. Other numbers allow absolute error up to `1e-12 × max(1, |expected|)`.
4. Preserve the original input and expected values together. Include both the reference version and a hand-checkable regression for any convention change. Do not use Rust outputs to set their own expected values.

The corpus combines published teaching inputs with extra synthetic boundaries, alternate periods and two-clock cases. Counts and limitations are in [the catalog](../docs/ALGORITHMS.md). The package tests independently check formulas and stream behavior. A passing corpus establishes compatibility on those cases only.

[MIT license](../LICENSE) · Copyright 2026 Islam Baraka (The Fintech Builder).
