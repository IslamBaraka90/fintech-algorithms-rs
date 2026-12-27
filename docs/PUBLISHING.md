# Publishing and maintaining the Rust libraries

GitHub stores the code, documentation and review history. **crates.io** is where Cargo finds a package by name. **docs.rs** builds searchable API documentation after a registry upload. All eight packages share this repository.

The GitHub workflow runs tests and packages code. Only the three commands in step 4 upload to crates.io. The first release uses version `0.1.0`. For later releases, start with step 6 and substitute the new version throughout this guide. Never republish a version that already exists.

## Package releases after Phase 1

Run the workspace checks below, benchmark the selected crate with `cargo bench -p PACKAGE --bench throughput` and inspect its package file list. Use the single-package dry run and publication commands with the intended package name. Verify the installation and documentation and tag each release separately, for example `tfb-ta-v0.1.0`. The steps below illustrate the original three-package release.

Publish dependencies before consumers. The first three crates are followed by `tfb-ta`, `tfb-actions`, `tfb-performance`, `tfb-validation` and `tfb-backtest`. The simulator depends on the performance library. Confirm each new version is available in the registry before building its dependents.

```powershell
$package = "tfb-backtest"
cargo run --locked -p tfb-verification --example research
cargo package --locked --list -p $package
cargo publish --locked --registry crates-io --dry-run -p $package
```

After reviewing CI and checking the version is new, remove `--dry-run` to upload the selected crate. In a fresh project run `cargo add PACKAGE@=VERSION` and test the published code. Share the package's link in the [workspace index](../README.md) and the corresponding docs.rs link. Verify that the example and the public function pages load before announcing it.

## 1. Get the repository

Install [Rust with rustup](https://rustup.rs/) and [Git](https://git-scm.com/downloads). On Windows, install the C++ build tools when the Rust installer prompts for the MSVC linker. The libraries themselves are Rust. Open PowerShell.

```powershell
git clone https://github.com/IslamBaraka90/fintech-algorithms-rs.git
cd fintech-algorithms-rs
rustup update stable
rustup component add rustfmt clippy
cargo --version
```

If you already have this folder, open PowerShell there and skip cloning. Run `git status` and `git remote -v` to confirm the directory, branch and destination. Pull the reviewed branch with `git pull --ff-only` on a clean checkout.

## 2. Check the release locally

The library minimum is Rust 1.85. Use current stable Cargo for multi-package checks. Run each command separately. Stop if one fails.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-features --all-targets --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo test --workspace --all-features --release --locked
cargo run --locked -p tfb-verification
$env:RUSTDOCFLAGS = "-D warnings"
cargo doc --workspace --all-features --no-deps --locked
Start-Process .\target\doc\tfb_indicators\index.html
```

Review `Cargo.toml`, the three package READMEs, MIT licensing, [the changelog](../CHANGELOG.md), synthetic data rights, and [GitHub checks](https://github.com/IslamBaraka90/fintech-algorithms-rs/actions). Confirm that the names and versions below are still available. A missing registry page does not reserve a name. Record the intended date and version in the changelog and commit any changes before releasing.

```powershell
git status --short
cargo package --list -p tfb-types
cargo package --list -p tfb-market-data
cargo package --list -p tfb-indicators
cargo publish --dry-run --locked -p tfb-types -p tfb-market-data -p tfb-indicators
```

The working tree should be clean. Inspect the file lists for secrets or unrelated data. The last command simulates the upload of all three crates together. The expected end is an aborted upload due to dry-run mode. A dry run checks packaging and compilation. It cannot guarantee registry ownership, availability or acceptance.

## 3. Set up your publishing account

1. Sign in at [crates.io](https://crates.io/) with the GitHub account that should own the packages. Add and verify your email in [account settings](https://crates.io/settings/profile).
2. Open [API tokens](https://crates.io/settings/tokens) and create a short-lived token. Allow publishing new crates for this first release. Later tokens need permission to publish updates to your specific crates.
3. Type `cargo login` locally. Paste the token **only at the Cargo prompt**. Keep it out of chat, screenshots, source code, workflow files and shell command arguments. Cargo can store the credential on disk. Revoke a leaked token immediately.

[Official Cargo publishing guide](https://doc.rust-lang.org/cargo/reference/publishing.html) · [Cargo login](https://doc.rust-lang.org/cargo/commands/cargo-login.html)

## 4. Publish once you are ready

**Publishing a version is generally permanent. You cannot overwrite that version.** Run the following one at a time. The shared types must be available first. Check the corresponding registry page after each successful upload and wait for the index if necessary.

```powershell
cargo publish --locked -p tfb-types
```

Check [tfb-types](https://crates.io/crates/tfb-types). After Cargo can resolve it, run

```powershell
cargo publish --locked -p tfb-market-data
```

Check [tfb-market-data](https://crates.io/crates/tfb-market-data), then run

```powershell
cargo publish --locked -p tfb-indicators
```

Check [tfb-indicators](https://crates.io/crates/tfb-indicators). If a later upload fails, keep the already published versions. Check the registry before retrying a timed-out command. Fix the remaining package and retry only that package. For a name conflict update package names, dependency entries, imports, example commands and links before releasing. Re-run tests and packaging.

After the release run `cargo logout` and revoke the temporary token in the browser. [Cargo publish reference](https://doc.rust-lang.org/cargo/commands/cargo-publish.html)

## 5. Share the documentation

You can share the [repository README](https://github.com/IslamBaraka90/fintech-algorithms-rs#readme), [catalog](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/docs/ALGORITHMS.md) and the three package guides immediately. For local API documentation open `target/doc/tfb_types/index.html`, `target/doc/tfb_market_data/index.html` or `target/doc/tfb_indicators/index.html` after step 2.

After publication, [docs.rs builds documentation automatically](https://docs.rs/about/builds). Wait for each build and check it before announcing the registry links. If a build fails, open its build log, reproduce the issue locally, fix it and publish a patch if needed.

| Package | Versioned API reference | Installation |
|---|---|---|
| tfb-types | [docs.rs/tfb-types/0.1.0](https://docs.rs/tfb-types/0.1.0/tfb_types/) | `cargo add tfb-types@0.1.0` |
| tfb-market-data | [docs.rs/tfb-market-data/0.1.0](https://docs.rs/tfb-market-data/0.1.0/tfb_market_data/) | `cargo add tfb-market-data@0.1.0` |
| tfb-indicators | [docs.rs/tfb-indicators/0.1.0](https://docs.rs/tfb-indicators/0.1.0/tfb_indicators/) | `cargo add tfb-indicators@0.1.0` |

Create a new throwaway project outside this checkout and test installation from the registry.

```powershell
Push-Location $env:TEMP
cargo new tfb-first-install
cd tfb-first-install
cargo add tfb-types@0.1.0 tfb-market-data@0.1.0 tfb-indicators@0.1.0
cargo check
Pop-Location
```

Use an unused directory name if it already exists. Tag the exact commit that produced the packages and push that tag from the repository root.

```powershell
git tag -a v0.1.0 -m "The Fintech Builder Rust 0.1.0"
git push origin v0.1.0
```

Open [GitHub Releases](https://github.com/IslamBaraka90/fintech-algorithms-rs/releases/new), select the existing tag, and include the changes, install commands, documentation links, compatibility notes and replay. Update the README to show registry install commands. On the website, add a Rust section to the 16 lessons with links to the relevant crate, API function and example.

## 6. Maintain later releases

For a compatible fix, bump the workspace version to `0.1.1`. When a dependent crate needs the new shared API, raise its minimum dependency version too. For incompatible pre-1.0 changes, move to `0.2.0` and document migration. Update `Cargo.lock` using Cargo, repeat the checks and commit the reviewed changes. Use separate versions in member manifests if the packages later diverge.

A bad release can be [yanked](https://doc.rust-lang.org/cargo/commands/cargo-yank.html) to discourage new resolutions. Existing lockfiles can still select it. Publish a corrected version and explain the issue. For future releases, consider [crates.io Trusted Publishing](https://crates.io/docs/trusted-publishing/) with a protected GitHub environment. The initial workflow deliberately has no release credentials.
