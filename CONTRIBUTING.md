# Contributing

Use the stable Rust toolchain for formatting and linting. Library code supports Rust 1.85 and later. Each public item requires documentation. Keep synthetic fixtures free of client or provider data.

1. Start from a branch and add a failing test for the specific behavior.
2. Identify the topic ID and convention in [the catalog](docs/ALGORITHMS.md). Document intentional differences.
3. Change the implementation, add a working example where appropriate, and update the changelog.
4. Run the local checks in [the release guide](docs/PUBLISHING.md#2-check-the-release-locally). Include relevant results in the pull request.

Keep the public dependencies acyclic. The two algorithm packages depend on `tfb-types`. Put cross-package demonstrations and large parity fixtures in `verification`. See [fixture provenance](verification/README.md) before changing expected outputs.

For ordinary bugs use [Issues](https://github.com/IslamBaraka90/fintech-algorithms-rs/issues) with the crate version, platform, minimal synthetic input, expected result and actual result. Never include tokens, customer data or live orders.
