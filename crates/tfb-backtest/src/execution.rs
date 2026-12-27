use super::{Account, Bar, Config, Error, Result};
use serde::{Deserialize, Serialize};

/// Direction relative to current inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Increase shares.
    Buy,
    /// Reduce shares.
    Sell,
}

/// Disposition of the requested trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// All requested shares traded.
    Filled,
    /// Purchase plus commission exceeds cash.
    InsufficientCash,
    /// Slippage would leave no positive sale price.
    ZeroPrice,
}

/// Order attempt at a subsequent opening tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Execution {
    /// Actual opening timestamp.
    pub open_at: u64,
    /// Trade direction.
    pub side: Side,
    /// Requested change in shares.
    pub requested: u64,
    /// Full fill or rejection.
    pub outcome: Outcome,
    /// Executed per-share price after slippage.
    pub price_cents: Option<u64>,
    /// Commission charged, zero if rejected.
    pub fee_cents: u64,
    /// Total adverse cost relative to the opening price.
    pub slippage_cents: u64,
}

pub(crate) fn overflow() -> Error {
    Error::new("account", "integer range exceeded")
}
fn rounded(value: u64, bps: u32) -> Result<u64> {
    u64::try_from((u128::from(value) * u128::from(bps)).div_ceil(10000)).map_err(|_| overflow())
}
/// Attempt a long-only target at an open. Match the entire target or preserve the original account.
/// No change in shares produces no execution. The replay engine enforces next-open timing.
pub fn execute(
    config: Config,
    account: Account,
    bar: Bar,
    target: u64,
) -> Result<(Account, Option<Execution>)> {
    config.validate()?;
    if bar.open_cents == 0 {
        return Err(Error::new("openCents", "must be positive"));
    }
    if (account.shares == 0) != (account.basis_cents == 0) {
        return Err(Error::new("basisCents", "must be zero exactly when flat"));
    }
    let qty = target.abs_diff(account.shares);
    if qty == 0 {
        return Ok((account, None));
    }
    let side = if target > account.shares {
        Side::Buy
    } else {
        Side::Sell
    };
    let attempt = |outcome, price_cents, fee_cents, slippage_cents| {
        Some(Execution {
            open_at: bar.open_at,
            side,
            requested: qty,
            outcome,
            price_cents,
            fee_cents,
            slippage_cents,
        })
    };
    let slip = rounded(bar.open_cents, config.slippage_bps)?;
    let price = match side {
        Side::Buy => bar.open_cents.checked_add(slip).ok_or_else(overflow)?,
        Side::Sell => bar.open_cents - slip,
    };
    if price == 0 {
        return Ok((account, attempt(Outcome::ZeroPrice, None, 0, 0)));
    }
    if side == Side::Buy && qty > account.cash_cents / price {
        return Ok((account, attempt(Outcome::InsufficientCash, None, 0, 0)));
    }
    let value = qty.checked_mul(price).ok_or_else(overflow)?;
    let fee = rounded(value, config.fee_bps)?;
    let mut next = account;
    match side {
        Side::Buy => {
            if fee > account.cash_cents - value {
                return Ok((account, attempt(Outcome::InsufficientCash, None, 0, 0)));
            }
            let debit = value + fee;
            next.cash_cents -= debit;
            next.basis_cents = next.basis_cents.checked_add(debit).ok_or_else(overflow)?;
        }
        Side::Sell => {
            let proceeds = value - fee;
            let released = (u128::from(account.basis_cents) * u128::from(qty)
                / u128::from(account.shares)) as u64;
            next.basis_cents -= released;
            next.realized_pnl_cents = next
                .realized_pnl_cents
                .checked_add(i128::from(proceeds) - i128::from(released))
                .ok_or_else(overflow)?;
            next.cash_cents = next.cash_cents.checked_add(proceeds).ok_or_else(overflow)?;
        }
    }
    next.shares = target;
    Ok((
        next,
        attempt(
            Outcome::Filled,
            Some(price),
            fee,
            slip.checked_mul(qty).ok_or_else(overflow)?,
        ),
    ))
}
