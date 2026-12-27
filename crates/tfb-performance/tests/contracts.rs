//! Hand-calculated and invariant tests independent of the reference vectors.
use tfb_performance::*;
#[test]
fn compounding_is_multiplicative() {
    let x = ReturnInput::holding(500., vec![-0.5, 1.]);
    let y = holding_period_return(&x).unwrap();
    assert_eq!((y.ending_value, y.cumulative_return), (500., 0.));
    assert_eq!(
        simple_return(&ReturnInput::new(200., 50.))
            .unwrap()
            .percentage_return,
        -75.
    );
}
#[test]
fn sample_divisor_and_scaling() {
    let a = sample_volatility(&[-0.25, 0., 0.25], 4.).unwrap();
    assert_eq!(a.periodic_volatility, 0.25);
    assert_eq!(a.annualized_volatility, 0.5);
    assert_eq!(
        sample_volatility(&[0.125; 10], 252.)
            .unwrap()
            .annualized_volatility,
        0.
    );
}
#[test]
fn decline_indices_and_ties() {
    let a = worst_decline(&[4., 4., 2., 2., 4., 8., 4.]).unwrap();
    assert_eq!(
        a,
        Decline {
            depth: -0.5,
            peak: 0,
            trough: 2,
            recovery: Some(4)
        }
    );
    let b = worst_decline(&[1., 2., 1., 4., 0.]).unwrap();
    assert_eq!(
        b,
        Decline {
            depth: -1.,
            peak: 3,
            trough: 4,
            recovery: None
        }
    );
    assert_eq!(maximum_drawdown(&[9.]).unwrap(), 0.);
    assert_eq!(cumulative_return(&[10., 0.]).unwrap(), -1.);
}
#[test]
fn streaming_every_prefix_and_atomic_errors() {
    let mut s = DrawdownStream::default();
    let xs: Vec<_> = (0..240)
        .map(|i| f64::from((i * 13) % 23 - 11) / 100.)
        .collect();
    let mut e = vec![1.];
    for (i, &x) in xs.iter().enumerate() {
        let b = drawdown_path(&xs[..=i]).unwrap();
        assert_eq!(s.update(x).unwrap(), b.drawdowns[i]);
        e.push(s.wealth());
        assert_eq!(s.maximum_drawdown(), maximum_drawdown(&e).unwrap());
        let old = s;
        assert!(s.update(f64::NAN).is_err());
        assert_eq!(old, s);
    }
    s.reset();
    assert_eq!(s, DrawdownStream::default());
}
#[test]
fn invalid_inputs_and_overflow() {
    for bad in [&[][..], &[0.], &[1., -1.], &[1., f64::INFINITY]] {
        assert!(cumulative_return(bad).is_err());
        assert!(maximum_drawdown(bad).is_err());
    }
    assert!(sample_volatility(&[1.], 12.).is_err());
    assert!(sample_volatility(&[0., 0.], 0.).is_err());
    assert!(drawdown_path(&[]).is_err());
    assert_eq!(drawdown_path(&[0., f64::NAN]).unwrap_err().index, Some(1));
    assert!(simple_return(&ReturnInput::new(0.01, f64::MAX)).is_err());
    let mut s = DrawdownStream::default();
    s.update(f64::MAX).unwrap();
    let old = s;
    assert!(s.update(2.).is_err());
    assert_eq!(s, old);
}
#[test]
fn lesson_wipeout_conventions_are_distinct() {
    assert!(holding_period_return(&ReturnInput::holding(1., vec![-1.])).is_err());
    assert_eq!(
        drawdown_path(&[-1., 0.5]).unwrap().drawdowns,
        vec![-1., -1.]
    );
    assert_eq!(drawdown_path(&[-1.5]).unwrap().maximum_drawdown, -1.5);
}
