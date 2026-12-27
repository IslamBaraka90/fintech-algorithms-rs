use crate::{Error, Fields, Result, nonnegative, time};
use serde::{Deserialize, Serialize};
use tfb_types::Quote;
/// Expected market operating state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SessionState {
    /// active.
    Active,
    /// inactive.
    Inactive,
    /// halted.
    Halted,
}

/// Detector input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// quote.
    Quote,
    /// heartbeat.
    Heartbeat,
    /// check.
    Check,
}

/// One observation in receiver order. Checks advance time without refreshing liveness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectorEvent {
    /// Type of event.
    pub kind: EventKind,
    /// Receiver timestamp.
    pub observed_ts: String,
    /// Session identifier.
    pub session_id: String,
    /// Current market state.
    pub session_state: SessionState,
    /// Whether activity is expected now.
    pub activity_expected: bool,
    /// Source time required for quotes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_event_ts: Option<String>,
    /// Quotes require a verified clock domain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock_sync_ok: Option<bool>,
    /// Positive bid for a quote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bid: Option<f64>,
    /// Positive ask for a quote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<f64>,
    /// Provider metadata, for example event_id.
    #[serde(flatten)]
    pub extra: Fields,
}

/// Nonnegative time limits in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetectorConfig {
    /// Maximum elapsed time from quote creation.
    pub max_source_event_age_ms: f64,
    /// Maximum quote latency.
    pub max_transport_age_ms: f64,
    /// Inclusive age at which an unchanged pair is flagged.
    pub unchanged_threshold_ms: f64,
    /// Maximum time since quote or heartbeat.
    pub heartbeat_timeout_ms: f64,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        Self {
            max_source_event_age_ms: 1200.,
            max_transport_age_ms: 250.,
            unchanged_threshold_ms: 3000.,
            heartbeat_timeout_ms: 1200.,
        }
    }
}
/// Quote quality at an observation, including all applicable reason codes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuoteStatus {
    /// Original event.
    #[serde(flatten)]
    pub event: DetectorEvent,
    /// Elapsed time since quote generation.
    pub source_event_age_ms: Option<i64>,
    /// Transport latency of the most recent quote.
    pub last_transport_age_ms: Option<i64>,
    /// Elapsed time since bid or ask changed.
    pub unchanged_duration_ms: Option<i64>,
    /// Elapsed time since the feed sent a message.
    pub heartbeat_age_ms: Option<i64>,
    /// Quote age above limit.
    pub source_event_age_exceeded: bool,
    /// Latency above limit.
    pub transport_late: bool,
    /// Pair unchanged for at least the threshold.
    pub unchanged_threshold_reached: bool,
    /// Expected heartbeat timed out.
    pub heartbeat_lost: bool,
    /// Expected active trading with an old or unchanged quote.
    pub business_stale: bool,
    /// All active-market usability checks passed.
    pub usable_for_active_market: bool,
    /// Ordered diagnostic flags.
    pub reasons: Vec<String>,
}

#[derive(Default, Debug, Clone)]
struct Session {
    id: String,
    message: Option<i64>,
    source: Option<i64>,
    transport: Option<i64>,
    pair: Option<Quote>,
    changed: Option<i64>,
}
/// State for one instrument and feed. Observation times must never decrease.
#[derive(Debug, Clone, Default)]
pub struct StaleQuoteDetector {
    config: DetectorConfig,
    last: Option<i64>,
    session: Session,
}
impl StaleQuoteDetector {
    /// Validate all thresholds before processing.
    pub fn new(config: DetectorConfig) -> Result<Self> {
        for limit in [
            config.max_source_event_age_ms,
            config.max_transport_age_ms,
            config.unchanged_threshold_ms,
            config.heartbeat_timeout_ms,
        ] {
            nonnegative("threshold", limit)?;
        }
        Ok(Self {
            config,
            ..Self::default()
        })
    }
    /// Discard all time and session history.
    pub fn reset(&mut self) {
        self.last = None;
        self.session = Session::default();
    }
    /// Check clock and price validity before changing any prior state.
    pub fn process(&mut self, event: &DetectorEvent) -> Result<QuoteStatus> {
        let now = time(&event.observed_ts, "observed_ts")?;
        if event.session_id.trim().is_empty() {
            return Err(Error::new("session_id", "empty"));
        }
        if self.last.is_some_and(|t| t > now) {
            return Err(Error::new("observed_ts", "decreasing time"));
        }
        let changed_session = self.session.id != event.session_id;
        let quote = if event.kind == EventKind::Quote {
            if event.clock_sync_ok != Some(true) {
                return Err(Error::new("clock_sync_ok", "unverified clocks"));
            }
            let source = time(
                event.source_event_ts.as_deref().unwrap_or_default(),
                "source_event_ts",
            )?;
            if source > now {
                return Err(Error::new("source_event_ts", "negative transport age"));
            }
            if !changed_session && self.session.source.is_some_and(|t| t > source) {
                return Err(Error::new("source_event_ts", "decreasing source time"));
            }
            Some((
                source,
                Quote::new(event.bid.unwrap_or_default(), event.ask.unwrap_or_default())?,
            ))
        } else {
            None
        };
        self.last = Some(now);
        let s = &mut self.session;
        if changed_session {
            *s = Session {
                id: event.session_id.clone(),
                ..Session::default()
            };
        }
        if event.kind != EventKind::Check {
            s.message = Some(now);
        }
        if let Some((source, pair)) = quote {
            s.source = Some(source);
            s.transport = Some(now - source);
            if s.pair != Some(pair) {
                s.pair = Some(pair);
                s.changed = Some(now);
            }
        }
        let c = self.config;
        let source_event_age_ms = s.source.map(|t| now - t);
        let heartbeat_age_ms = s.message.map(|t| now - t);
        let unchanged_duration_ms = s.changed.map(|t| now - t);
        let source_event_age_exceeded =
            source_event_age_ms.is_some_and(|x| x as f64 > c.max_source_event_age_ms);
        let transport_late = s
            .transport
            .is_some_and(|x| x as f64 > c.max_transport_age_ms);
        let unchanged_threshold_reached =
            unchanged_duration_ms.is_some_and(|x| x as f64 >= c.unchanged_threshold_ms);
        let heartbeat_lost = event.activity_expected
            && heartbeat_age_ms.is_some_and(|x| x as f64 > c.heartbeat_timeout_ms);
        let active = event.session_state == SessionState::Active;
        let business_stale = active
            && event.activity_expected
            && (source_event_age_exceeded || unchanged_threshold_reached);
        let usable_for_active_market =
            active && s.pair.is_some() && !business_stale && !transport_late && !heartbeat_lost;
        let reasons = [
            (s.pair.is_none(), "NO_QUOTE"),
            (source_event_age_exceeded, "SOURCE_EVENT_AGE"),
            (transport_late, "TRANSPORT_AGE"),
            (unchanged_threshold_reached, "UNCHANGED_DURATION"),
            (heartbeat_lost, "HEARTBEAT_TIMEOUT"),
            (business_stale, "BUSINESS_STALE"),
            (
                event.session_state == SessionState::Halted,
                "SESSION_HALTED",
            ),
            (
                event.session_state == SessionState::Inactive,
                "SESSION_INACTIVE",
            ),
        ]
        .into_iter()
        .filter(|(flag, _)| *flag)
        .map(|(_, code)| code.to_owned())
        .collect();
        Ok(QuoteStatus {
            event: event.clone(),
            source_event_age_ms,
            last_transport_age_ms: s.transport,
            unchanged_duration_ms,
            heartbeat_age_ms,
            source_event_age_exceeded,
            transport_late,
            unchanged_threshold_reached,
            heartbeat_lost,
            business_stale,
            usable_for_active_market,
            reasons,
        })
    }
}
/// Evaluate a single feed in observation order, resetting quote state at session changes.
pub fn detect_stale_quotes(
    events: &[DetectorEvent],
    config: DetectorConfig,
) -> Result<Vec<QuoteStatus>> {
    let mut state = StaleQuoteDetector::new(config)?;
    events
        .iter()
        .enumerate()
        .map(|(i, e)| state.process(e).map_err(|err| err.at(i)))
        .collect()
}
