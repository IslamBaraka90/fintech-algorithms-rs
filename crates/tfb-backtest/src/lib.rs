#![doc = include_str!("../README.md")]
use serde::{Deserialize, Serialize};
use tfb_performance::{cumulative_return, maximum_drawdown};
use tfb_types::{Error, Result};
mod execution;
pub use execution::{Execution, Outcome, Side, execute};
/// One fully funded account, with costs in basis points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Starting cash, strictly positive.
    pub initial_cash_cents: u64,
    /// Commission on executed value, from zero to 10,000.
    pub fee_bps: u32,
    /// Adverse change to the opening price, from zero to 9,999.
    pub slippage_bps: u32,
}

impl Config {
    /// Set initial cash with zero fees and slippage.
    pub fn new(initial_cash_cents: u64) -> Self {
        Self {
            initial_cash_cents,
            fee_bps: 0,
            slippage_bps: 0,
        }
    }
    /// Check the funding and cost limits.
    pub fn validate(&self) -> Result<()> {
        if self.initial_cash_cents == 0 {
            return Err(Error::new("initialCashCents", "must be positive"));
        }
        if self.fee_bps > 10000 || self.slippage_bps >= 10000 {
            return Err(Error::new(
                "costs",
                "fee up to 10000 bps and slippage below 10000 bps required",
            ));
        }
        Ok(())
    }
}
/// An opening execution opportunity and a close observable at the decision tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    /// First tradable tick.
    pub open_at: u64,
    /// Original close and decision tick, strictly later.
    pub close_at: u64,
    /// Positive opening price per share.
    pub open_cents: u64,
    /// Positive closing price per share.
    pub close_cents: u64,
}

/// Replacement close visible to later decisions only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Correction {
    /// Original bar close to replace in the strategy history.
    pub close_at: u64,
    /// First tick the revised close is observable.
    pub available_at: u64,
    /// New positive price per share.
    pub close_cents: u64,
}

/// Cash, integer inventory and cost basis including entry fees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Uninvested cash.
    pub cash_cents: u64,
    /// Whole shares currently held.
    pub shares: u64,
    /// Remaining acquisition cost.
    pub basis_cents: u64,
    /// Realized proceeds net of fees and released cost basis.
    pub realized_pnl_cents: i128,
}

impl Account {
    /// Start a new account without a position.
    pub fn funded(cash_cents: u64) -> Self {
        Self {
            cash_cents,
            shares: 0,
            basis_cents: 0,
            realized_pnl_cents: 0,
        }
    }
}
/// Instructions at the close, applied only at the next listed open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// Keep the current position with no order.
    Hold,
    /// Request this many whole shares in total. Zero closes the position.
    Target(u64),
}
/// Borrowed, point-in-time inputs. The last history item is the current close.
#[derive(Debug)]
pub struct View<'a> {
    /// Bars observed so far with only revisions available at this decision.
    pub history: &'a [Bar],
    /// Account after the opening execution.
    pub account: Account,
    /// Current portfolio value at the original closing price.
    pub equity_cents: u64,
}
/// One opening execution, closing mark and decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// Decision tick.
    pub close_at: u64,
    /// Result of the previous close's order at this open.
    pub execution: Option<Execution>,
    /// Updates newly visible at this close.
    pub corrections_applied: usize,
    /// Post-execution account.
    pub account: Account,
    /// Cash plus shares times original closing price.
    pub equity_cents: u64,
    /// Marked value minus remaining cost.
    pub unrealized_pnl_cents: i128,
    /// Next-open instruction.
    pub decision: Decision,
}

/// Complete reproducible inputs, decisions, ledger and summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replay {
    /// Starting conditions.
    pub config: Config,
    /// Unmodified input tape.
    pub bars: Vec<Bar>,
    /// Revision tape in knowledge order.
    pub corrections: Vec<Correction>,
    /// Exactly one record per input bar.
    pub records: Vec<Record>,
    /// Order left at the last close without a next open.
    pub unfilled_target: Option<u64>,
    /// Total commissions on filled orders.
    pub fees_cents: u64,
    /// Total adverse price cost on filled orders.
    pub slippage_cents: u64,
    /// Ending equity relative to initial funding, minus one.
    pub cumulative_return: f64,
    /// Worst signed peak-to-trough decline including initial capital.
    pub maximum_drawdown: f64,
}

use execution::overflow;

fn check(bars: &[Bar], changes: &[Correction]) -> Result<()> {
    if bars.is_empty() {
        return Err(Error::new("bars", "at least one bar is required"));
    }
    for (i, b) in bars.iter().enumerate() {
        if b.open_at >= b.close_at || (i > 0 && b.open_at <= bars[i - 1].close_at) {
            return Err(Error::new(
                "bars",
                "require strictly ordered, nonoverlapping opens and closes",
            )
            .at(i));
        }
        if b.open_cents == 0 || b.close_cents == 0 {
            return Err(Error::new("bars", "prices must be positive").at(i));
        }
    }
    for (i, c) in changes.iter().enumerate() {
        if c.close_cents == 0
            || c.available_at <= c.close_at
            || bars
                .binary_search_by_key(&c.close_at, |b| b.close_at)
                .is_err()
        {
            return Err(Error::new(
                "corrections",
                "need a positive close, existing bar and later receipt",
            )
            .at(i));
        }
        if i > 0 {
            let prev = changes[i - 1];
            if (prev.available_at, prev.close_at) >= (c.available_at, c.close_at) {
                return Err(Error::new(
                    "corrections",
                    "sort uniquely by availability then original close",
                )
                .at(i));
            }
        }
    }
    Ok(())
}
/// Process one open and close at a time. Expose revisions only at or after their availability.
/// The callback supplies the desired position for the next open. No order can trade on its decision bar.
pub fn replay(
    config: Config,
    bars: &[Bar],
    corrections: &[Correction],
    mut decide: impl FnMut(&View<'_>) -> Decision,
) -> Result<Replay> {
    config.validate()?;
    check(bars, corrections)?;
    let mut account = Account::funded(config.initial_cash_cents);
    let mut history = Vec::with_capacity(bars.len());
    let mut records = Vec::with_capacity(bars.len());
    let mut equity = vec![config.initial_cash_cents as f64];
    let (mut fees_cents, mut slippage_cents, mut next) = (0u64, 0u64, 0usize);
    let mut pending = None;
    for (i, &bar) in bars.iter().enumerate() {
        let execution = if let Some(target) = pending {
            let (new, attempt) = execute(config, account, bar, target).map_err(|e| e.at(i))?;
            account = new;
            if let Some(order) = &attempt {
                fees_cents = fees_cents
                    .checked_add(order.fee_cents)
                    .ok_or_else(|| overflow().at(i))?;
                slippage_cents = slippage_cents
                    .checked_add(order.slippage_cents)
                    .ok_or_else(|| overflow().at(i))?;
            }
            attempt
        } else {
            None
        };
        history.push(bar);
        let before = next;
        while let Some(c) = corrections
            .get(next)
            .filter(|c| c.available_at <= bar.close_at)
        {
            let j = history
                .binary_search_by_key(&c.close_at, |b| b.close_at)
                .map_err(|_| Error::new("corrections", "unknown prior bar").at(next))?;
            history[j].close_cents = c.close_cents;
            next += 1;
        }
        let value = account
            .shares
            .checked_mul(bar.close_cents)
            .ok_or_else(|| overflow().at(i))?;
        let equity_cents = account
            .cash_cents
            .checked_add(value)
            .ok_or_else(|| overflow().at(i))?;
        let unrealized_pnl_cents = i128::from(value) - i128::from(account.basis_cents);
        if i128::from(config.initial_cash_cents) + account.realized_pnl_cents + unrealized_pnl_cents
            != i128::from(equity_cents)
        {
            return Err(Error::new("account", "equity does not reconcile").at(i));
        }
        let decision = decide(&View {
            history: &history,
            account,
            equity_cents,
        });
        pending = match decision {
            Decision::Target(n) if n != account.shares => Some(n),
            _ => None,
        };
        records.push(Record {
            close_at: bar.close_at,
            execution,
            corrections_applied: next - before,
            account,
            equity_cents,
            unrealized_pnl_cents,
            decision,
        });
        equity.push(equity_cents as f64);
    }
    Ok(Replay {
        config,
        bars: bars.to_vec(),
        corrections: corrections.to_vec(),
        records,
        unfilled_target: pending,
        fees_cents,
        slippage_cents,
        cumulative_return: cumulative_return(&equity)?,
        maximum_drawdown: maximum_drawdown(&equity)?,
    })
}
impl Replay {
    /// Initial cash followed by each closing balance in cents.
    pub fn equity_curve(&self) -> Vec<u64> {
        std::iter::once(self.config.initial_cash_cents)
            .chain(self.records.iter().map(|r| r.equity_cents))
            .collect()
    }
    /// Rebuild executions and marks from recorded decisions. Verify each log entry and the summary.
    /// This checks internal consistency. Use [Self::reproduce] to check the strategy too.
    pub fn audit(&self) -> Result<()> {
        if self.records.len() != self.bars.len() {
            return Err(Error::new("records", "expected one record per bar"));
        }
        self.reproduce(|view| self.records[view.history.len() - 1].decision)
    }
    /// Run a fresh decision function against the saved tapes and compare the full report.
    pub fn reproduce(&self, decide: impl FnMut(&View<'_>) -> Decision) -> Result<()> {
        let other = replay(self.config, &self.bars, &self.corrections, decide)?;
        if let Some(i) = self
            .records
            .iter()
            .zip(&other.records)
            .position(|(a, b)| a != b)
        {
            return Err(Error::new("records", "decision or ledger mismatch").at(i));
        }
        if self != &other {
            return Err(Error::new("report", "record count or summary mismatch"));
        }
        Ok(())
    }
}
