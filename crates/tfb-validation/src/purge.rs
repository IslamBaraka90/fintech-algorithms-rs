use crate::LIMIT;
use serde::{Deserialize, Serialize};
use tfb_types::{Error, Result};
/// Half-open label interval in integer time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Span {
    /// Inclusive start.
    pub start: u32,
    /// Exclusive end.
    pub end: u32,
}

/// Contiguous held-out groups and their label spans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PurgeInput {
    /// Labels in strictly increasing start order.
    pub events: Vec<Span>,
    /// From two to thirty groups, no more than the event count.
    pub folds: usize,
}

/// One held-out group and the remaining label indices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fold {
    /// Held-out indices.
    pub test: Vec<usize>,
    /// Union of held-out intervals.
    pub spans: Vec<Span>,
    /// Indices overlapping held-out labels.
    pub purged: Vec<usize>,
    /// Remaining training indices.
    pub train: Vec<usize>,
    /// Training indices at or after the final test end.
    pub later: usize,
    /// Whether training is nonempty.
    pub feasible: bool,
}

/// Purged groups, including infeasible splits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurgeReport {
    /// One record per group.
    pub folds: Vec<Fold>,
    /// Number of groups retaining training examples.
    pub feasible_count: usize,
}

fn check(events: &[Span]) -> Result<()> {
    for (i, e) in events.iter().enumerate() {
        if e.end > LIMIT || e.end <= e.start {
            return Err(Error::new("events", "EVENT").at(i));
        }
        if i > 0 && e.start <= events[i - 1].start {
            return Err(Error::new("events", "ORDER").at(i));
        }
    }
    Ok(())
}
fn purge(events: &[Span], test: &[usize]) -> (Vec<Span>, Vec<usize>, Vec<usize>) {
    let mut spans: Vec<Span> = vec![];
    let mut excluded = vec![false; events.len()];
    for &i in test {
        excluded[i] = true;
        let e = &events[i];
        if let Some(last) = spans.last_mut().filter(|s| e.start <= s.end) {
            last.end = last.end.max(e.end);
        } else {
            spans.push(e.clone());
        }
    }
    let (mut j, mut purged, mut kept) = (0, vec![], vec![]);
    for (i, e) in events.iter().enumerate() {
        if excluded[i] {
            continue;
        }
        while j < spans.len() && spans[j].end <= e.start {
            j += 1;
        }
        if j < spans.len() && spans[j].start < e.end {
            purged.push(i);
        } else {
            kept.push(i);
        }
    }
    (spans, purged, kept)
}
/// D40-F01-A04. Split labels into balanced contiguous test groups and remove overlapping training labels.
pub fn purged_folds(x: &PurgeInput) -> Result<PurgeReport> {
    let n = x.events.len();
    let k = x.folds;
    if !(2..=2000).contains(&n) {
        return Err(Error::new("events", "SIZE"));
    }
    if !(2..=n.min(30)).contains(&k) {
        return Err(Error::new("folds", "FOLDS"));
    }
    check(&x.events)?;
    let mut folds = Vec::with_capacity(k);
    for g in 0..k {
        let start = g * (n / k) + g.min(n % k);
        let test: Vec<_> = (start..start + n / k + usize::from(g < n % k)).collect();
        let (spans, purged, train) = purge(&x.events, &test);
        let end = spans[spans.len() - 1].end;
        let later = train.iter().filter(|&&i| x.events[i].start >= end).count();
        let feasible = !train.is_empty();
        folds.push(Fold {
            test,
            spans,
            purged,
            train,
            later,
            feasible,
        });
    }
    let feasible_count = folds.iter().filter(|f| f.feasible).count();
    Ok(PurgeReport {
        folds,
        feasible_count,
    })
}

/// A label and the history its features read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Event {
    /// First label tick.
    pub start: u32,
    /// Exclusive label end.
    pub end: u32,
    /// Length of lookback immediately before the start.
    pub history: u32,
}

/// A fixed test set with a post-test time buffer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EmbargoInput {
    /// Labels in strictly increasing start order.
    pub events: Vec<Event>,
    /// Strictly increasing held-out indices.
    pub test: Vec<usize>,
    /// Positive or zero embargo length in clock ticks.
    pub duration: u32,
}

/// Audit of a feature history after label purging.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Read {
    /// Original label index.
    pub index: usize,
    /// First tick in its lookback.
    pub begin: u32,
    /// Exclusive end of lookback.
    pub until: u32,
    /// Nearest completed held-out end.
    pub last_test_end: Option<u32>,
    /// Lookback crosses that held-out boundary.
    pub reuses: bool,
    /// Start falls inside the embargo.
    pub blocked: bool,
}

/// Classification of each retained or excluded event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbargoReport {
    /// Held-out indices.
    pub test: Vec<usize>,
    /// Merged test intervals.
    pub spans: Vec<Span>,
    /// Overlapping training labels.
    pub purged: Vec<usize>,
    /// Additional removals due to embargo.
    pub blocked: Vec<usize>,
    /// Final training indices.
    pub train: Vec<usize>,
    /// Feature histories of all unpurged candidates.
    pub reads: Vec<Read>,
    /// Risky reads caught by the embargo.
    pub prevented: Vec<usize>,
    /// Risky reads still included.
    pub missed: Vec<usize>,
    /// Blocked reads without reuse.
    pub extra: Vec<usize>,
    /// Shortest integer embargo catching all observed reuse.
    pub minimum_duration: u32,
    /// Whether training remains nonempty.
    pub feasible: bool,
}

/// D40-F01-A06. Purge overlapping labels, then audit feature-history reuse and unnecessary exclusions.
pub fn audit_embargo(x: &EmbargoInput) -> Result<EmbargoReport> {
    let n = x.events.len();
    if !(2..=2000).contains(&n) {
        return Err(Error::new("events", "SIZE"));
    }
    if x.test.is_empty()
        || x.test.len() >= n
        || x.test.iter().any(|&i| i >= n)
        || x.test.windows(2).any(|a| a[0] >= a[1])
    {
        return Err(Error::new("test", "TEST"));
    }
    if x.duration > LIMIT {
        return Err(Error::new("duration", "DURATION"));
    }
    let labels: Vec<_> = x
        .events
        .iter()
        .map(|e| Span {
            start: e.start,
            end: e.end,
        })
        .collect();
    check(&labels)?;
    if let Some(i) = x.events.iter().position(|e| e.history > e.start) {
        return Err(Error::new("history", "HISTORY").at(i));
    }
    let (spans, purged, kept) = purge(&labels, &x.test);
    let (mut blocked, mut train, mut reads, mut prevented, mut missed, mut extra) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut j, mut minimum_duration) = (0usize, 0u32);
    for index in kept {
        let e = &x.events[index];
        let until = e.start;
        let begin = until - e.history;
        while j < spans.len() && spans[j].end <= until {
            j += 1;
        }
        let last_test_end = j.checked_sub(1).map(|k| spans[k].end);
        let removed = last_test_end.is_some_and(|end| until < end + x.duration);
        let reuses = last_test_end.is_some_and(|end| begin < end);
        if removed {
            blocked.push(index);
        } else {
            train.push(index);
        }
        if let Some(end) = last_test_end.filter(|_| reuses) {
            minimum_duration = minimum_duration.max(until - end + 1);
            if removed {
                prevented.push(index);
            } else {
                missed.push(index);
            }
        } else if removed {
            extra.push(index);
        }
        reads.push(Read {
            index,
            begin,
            until,
            last_test_end,
            reuses,
            blocked: removed,
        });
    }
    let feasible = !train.is_empty();
    Ok(EmbargoReport {
        test: x.test.clone(),
        spans,
        purged,
        blocked,
        train,
        reads,
        prevented,
        missed,
        extra,
        minimum_duration,
        feasible,
    })
}
