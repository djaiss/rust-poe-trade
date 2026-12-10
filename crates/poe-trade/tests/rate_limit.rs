//! Rate limiter: rules read from `X-Rate-Limit-*`, `Retry-After`, and never more requests
//! than a rule allows.

use poe_trade::rate_limit::{EndpointLimits, estimate_time, prevent_queue_creation};
use std::collections::HashMap;

/// Headers of a trade search answer with two IP rules: 8 per 10 s and 15 per 60 s.
fn headers(state: &str) -> HashMap<&'static str, String> {
    HashMap::from([
        ("x-rate-limit-rules", "Ip".to_owned()),
        ("x-rate-limit-ip", "8:10:60,15:60:120".to_owned()),
        ("x-rate-limit-ip-state", state.to_owned()),
    ])
}

fn adjust(limits: &mut EndpointLimits, h: &HashMap<&'static str, String>, now: f64) {
    limits.adjust(|name| h.get(name).map(String::as_str), 0.0, now);
}

/// Makes requests as fast as the limiter allows; returns their times (ms).
fn run(limits: &mut EndpointLimits, count: usize, mut now: f64) -> Vec<f64> {
    let mut times = Vec::new();
    while times.len() < count {
        let wait = limits.wait_time(now);
        if wait > 0.0 {
            now += wait;
            continue;
        }
        limits.borrow(now);
        times.push(now);
    }
    times
}

#[test]
fn reads_rules_from_headers() {
    let mut limits = EndpointLimits::default();
    adjust(&mut limits, &headers("1:10:0,1:60:0"), 0.0);
    let rules: Vec<(u32, f64)> = limits.limiters.iter().map(|l| (l.max, l.window)).collect();
    // APT's initial 1 per 5 s rule is gone, the server's rules replace it
    assert_eq!(rules, vec![(8, 10.0), (15, 60.0)]);
    // the server's state counts as requests already made
    assert!(limits.limiters.iter().all(|l| l.used(0.0) == 1));
}

#[test]
fn adds_api_latency_to_windows() {
    let mut limits = EndpointLimits::default();
    let h = headers("0:10:0,0:60:0");
    limits.adjust(|name| h.get(name).map(String::as_str), 2.0, 0.0);
    assert_eq!(limits.limiters[0].window, 12.0);
}

#[test]
fn bursts_to_match_server_state() {
    let mut limits = EndpointLimits::default();
    adjust(&mut limits, &headers("0:10:0,0:60:0"), 0.0);
    adjust(&mut limits, &headers("5:10:0,5:60:0"), 0.0);
    assert!(limits.limiters.iter().all(|l| l.used(0.0) == 5));
}

#[test]
fn never_exceeds_a_rule() {
    let mut limits = EndpointLimits::default();
    adjust(&mut limits, &headers("0:10:0,0:60:0"), 0.0);
    let times = run(&mut limits, 40, 0.0);
    for limiter in &limits.limiters {
        let window = limiter.window * 1000.0;
        let max = usize::try_from(limiter.max).expect("small");
        for (i, &t) in times.iter().enumerate() {
            let in_window = times[i..].iter().take_while(|&&u| u < t + window).count();
            assert!(
                in_window <= max,
                "{in_window} requests in {window} ms from {t}"
            );
        }
    }
    // the first 8 go at once, the 9th waits for the 10 s window
    assert_eq!(times[7], 0.0);
    assert_eq!(times[8], 10_000.0);
}

#[test]
fn retry_after_blocks_the_endpoint() {
    let mut limits = EndpointLimits::default();
    adjust(&mut limits, &headers("0:10:0,0:60:0"), 0.0);
    limits.retry_after(30.0, 1_000.0);
    assert_eq!(limits.wait_time(1_000.0), 30_000.0);
    assert_eq!(run(&mut limits, 1, 1_000.0), vec![31_000.0]);
}

#[test]
fn estimates_and_refuses_long_queues() {
    let mut limits = EndpointLimits::default();
    adjust(&mut limits, &headers("0:10:0,0:60:0"), 0.0);
    assert_eq!(estimate_time(9, &limits.limiters, true, 0.0), 10_000.0);
    run(&mut limits, 8, 0.0);
    // one more search would wait ~10 s: APT refuses instead of queueing
    let err = prevent_queue_creation(&[(1, &limits)], 0.0).expect_err("queue");
    assert_eq!(err.to_string(), "Retry after 10 seconds");
    assert!(prevent_queue_creation(&[(1, &limits)], 10_000.0).is_ok());
}
