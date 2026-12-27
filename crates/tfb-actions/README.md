# tfb-actions

Reconstruct historical index membership, reconcile event notices and adjust raw prices with explicit cash and share conventions.

[crates.io](https://crates.io/crates/tfb-actions) · [API reference](https://docs.rs/tfb-actions/latest/tfb_actions/) · [Source](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/crates/tfb-actions)

```sh
cargo add tfb-actions
```

Rust 1.85 or later. The algorithms use safe Rust and run locally.

## Adjust a two-for-one split

```rust
use tfb_actions::{SplitInput, backward_split_adjustment};
let raw = SplitInput {
    prices: vec![200., 210., 105., 110.],
    volumes: vec![10., 12., 24., 15.],
    event_index: 2, post_split_shares_per_pre_split_share: 2.,
};
let adjusted = backward_split_adjustment(&raw)?;
assert_eq!(adjusted.adjusted_prices, [100., 105., 105., 110.]);
assert_eq!(adjusted.adjusted_volumes, [20., 24., 24., 15.]);
# Ok::<(), tfb_actions::Error>(())
```

Supply raw data once for a single split. The first post-event row is unchanged except for six-place rounding. A fractional ratio represents a reverse split. Volumes are market quantities. A portfolio's share count and cost basis are separate accounting records.

## Cash dividends

Use `cash_dividend_adjustment` with positive raw closes and a nonempty revision history. An observation after the cutoff is rejected. The last visible revision of each event wins. The report records unavailable, cancelled and excluded special events. Convert foreign cash at the supplied visible rate, then apply withholding in net mode. For simultaneous distributions, sum eligible cash before computing the backward factor.

The factor is the ex-date close divided by that close plus effective cash. Multiply only earlier prices. The latest price stays on its raw basis. The output reports price returns and cash-inclusive returns separately. Do not add the cash again to a return derived from the adjusted series. Internal factors retain binary64 precision. Displayed numbers are rounded to 12 decimal places.

## Reconstruct membership

`historical_constituents` selects versions available by `known_at` and effective by `effective_at`. Use UTC timestamps ending in Z, stable IDs and contiguous revisions starting at 1. Distinct event IDs must provide a continuous sequence after the selected anchor. Within each instant, operations sort by effective order, then sequence. Deletions precede additions in one event.

```rust
use tfb_actions::{MembershipInput, MembershipStatus, RecordStatus, Snapshot, historical_constituents};
let at = "2026-01-01T12:00:00Z".to_string();
let snapshot = Snapshot {
    index_id: "DEMO".into(), snapshot_id: "base".into(), revision: 1,
    effective_at: at.clone(), available_at: at.clone(), last_sequence: 0,
    status: RecordStatus::Active, security_ids: vec!["S1".into()], source_id: "example".into(),
};
let request = MembershipInput {
    index_id: "DEMO".into(), effective_at: at.clone(), known_at: at,
    snapshots: vec![snapshot], events: vec![],
};
let result = historical_constituents(&request)?;
assert_eq!(result.status, MembershipStatus::Resolved);
assert_eq!(result.security_ids, ["S1"]);
# Ok::<(), tfb_actions::Error>(())
```

Check `status` first. Unresolved results deliberately have empty membership. An unusually large gap of over 10,000 entries receives a bounded diagnostic. Time comparisons use milliseconds. Use consistently cased ASCII identifiers for the same ordering as reference fixtures. Invalid input produces an error before any partial output.

## Reconcile notices

`reconcile_corporate_action` picks the latest notice per source by availability, version and message ID. Among those, the highest source rank wins, followed by latest availability, highest version and ascending source name. Conflicting top sources abstain even when the report shows a leading candidate. Check `applicable`, conflicts and UTC effective date separately. Provider authority ranks and tax rates come from the caller.

[Reference cases and verification](https://github.com/IslamBaraka90/fintech-algorithms-rs/tree/main/verification) · [Algorithm catalog](https://github.com/IslamBaraka90/fintech-algorithms-rs/blob/main/docs/ALGORITHMS.md)
