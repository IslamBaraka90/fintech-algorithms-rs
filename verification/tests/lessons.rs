//! Compile and run the standalone Rust programs shown on the corresponding lessons.
macro_rules! lesson {
    ($name:ident) => {
        mod $name {
            include!(concat!("../lessons/", stringify!($name), ".rs"));
            #[test]
            fn runs() {
                main().unwrap();
            }
        }
    };
}
lesson!(time_bars);
lesson!(volume_bars);
lesson!(validate_bars);
lesson!(detect_stale_quotes);
lesson!(resolve_trades);
lesson!(diagnose_gap);
lesson!(as_of_snapshot);
lesson!(detect_adjustment_basis_drift);
lesson!(sma);
lesson!(ema);
lesson!(rma);
lesson!(macd);
lesson!(rsi);
lesson!(true_range);
lesson!(atr);
lesson!(bollinger_bands);
lesson!(doji);
lesson!(hammer);
lesson!(bullish_engulfing);
lesson!(bearish_engulfing);
lesson!(detect_causal_pivots);
lesson!(rolling_support_and_resistance);
lesson!(backward_split_adjustment);
lesson!(cash_dividend_adjustment);
lesson!(historical_constituents);
lesson!(reconcile_corporate_action);
lesson!(simple_return);
lesson!(holding_period_return);
lesson!(volatility);
lesson!(drawdown);
lesson!(expanding_backtest);
lesson!(rolling_backtest);
lesson!(walk_forward);
lesson!(purged_folds);
lesson!(audit_embargo);
lesson!(audit_look_ahead);
