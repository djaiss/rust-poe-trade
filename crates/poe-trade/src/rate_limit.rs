//! Client-side rate limiting, port of `trade/RateLimiter.ts` and of `adjustRateLimits` /
//! `preventQueueCreation` (`trade/common.ts`).
//!
//! APT awaits promises; here time is an explicit parameter (milliseconds on any monotonic
//! clock): callers ask how long to wait, sleep, then borrow. That keeps the logic testable.
//! `Retry-After` (sent with HTTP 429) blocks the endpoint until it expires.

/// One rule: at most `max` requests per `window` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct RateLimiter {
    pub max: u32,
    pub window: f64,
    /// Release times (ms) of the requests counted in the window, ascending.
    stack: Vec<f64>,
}

impl RateLimiter {
    #[must_use]
    pub fn new(max: u32, window: f64) -> Self {
        Self {
            max,
            window,
            stack: Vec::new(),
        }
    }

    fn prune(&mut self, now: f64) {
        self.stack.retain(|&released| released > now);
    }

    /// Requests counted in the window at `now`.
    #[must_use]
    pub fn used(&self, now: f64) -> usize {
        self.stack.iter().filter(|&&r| r > now).count()
    }

    /// `available`.
    #[must_use]
    pub fn available(&self, now: f64) -> usize {
        usize::try_from(self.max)
            .unwrap_or(usize::MAX)
            .saturating_sub(self.used(now))
    }

    /// `isFullyUtilized`.
    #[must_use]
    pub fn is_fully_utilized(&self, now: f64) -> bool {
        self.available(now) == 0
    }

    /// Counts one request made at `now` (`wait()` once free).
    pub fn borrow(&mut self, now: f64) {
        self.prune(now);
        let released = now + self.window * 1000.0;
        let at = self.stack.partition_point(|&r| r <= released);
        self.stack.insert(at, released);
    }

    /// Milliseconds until a request is allowed (0 when one is available).
    #[must_use]
    pub fn wait_time(&self, now: f64) -> f64 {
        if !self.is_fully_utilized(now) {
            return 0.0;
        }
        // the oldest request leaving the window frees one slot
        let need = self.used(now) + 1 - usize::try_from(self.max).unwrap_or(usize::MAX);
        let live: Vec<f64> = self.stack.iter().copied().filter(|&r| r > now).collect();
        live.get(need - 1).map_or(0.0, |r| r - now)
    }

    /// `isEqualLimit`.
    #[must_use]
    #[allow(clippy::float_cmp, reason = "windows come from the same header values")]
    pub fn is_equal_limit(&self, max: u32, window: f64) -> bool {
        self.max == max && self.window == window
    }
}

/// The limiters of one endpoint (`RATE_LIMIT_RULES.SEARCH`…) and its `Retry-After` block.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointLimits {
    pub limiters: Vec<RateLimiter>,
    /// Requests are refused by the server until this time (ms).
    pub blocked_until: Option<f64>,
}

impl Default for EndpointLimits {
    /// APT's initial rule before the server tells its own: 1 request per 5 seconds.
    fn default() -> Self {
        Self {
            limiters: vec![RateLimiter::new(1, 5.0)],
            blocked_until: None,
        }
    }
}

impl EndpointLimits {
    /// Milliseconds to wait before the next request (`RateLimiter.waitMulti`).
    #[must_use]
    pub fn wait_time(&self, now: f64) -> f64 {
        let blocked = self.blocked_until.map_or(0.0, |t| (t - now).max(0.0));
        self.limiters
            .iter()
            .map(|l| l.wait_time(now))
            .fold(blocked, f64::max)
    }

    /// Counts a request in every limiter; call when [`Self::wait_time`] is 0.
    pub fn borrow(&mut self, now: f64) {
        for limiter in &mut self.limiters {
            limiter.borrow(now);
        }
    }

    /// Records `Retry-After: seconds` from a 429 answer.
    pub fn retry_after(&mut self, seconds: f64, now: f64) {
        let until = now + seconds * 1000.0;
        self.blocked_until = Some(self.blocked_until.map_or(until, |b| b.max(until)));
    }

    /// `adjustRateLimits`: syncs the limiters with the `X-Rate-Limit-*` headers of an answer.
    /// `header` reads a header by lower-case name; `api_latency_s` is `apiLatencySeconds`.
    pub fn adjust<'h>(
        &mut self,
        header: impl Fn(&str) -> Option<&'h str>,
        api_latency_s: f64,
        now: f64,
    ) {
        let Some(rules) = header("x-rate-limit-rules") else {
            return;
        };
        let rules: Vec<&str> = rules.split(',').collect();
        let limits: Vec<&str> = rules
            .iter()
            .map(|r| header(&format!("x-rate-limit-{}", r.to_ascii_lowercase())).unwrap_or(""))
            .collect();
        let states: Vec<&str> = rules
            .iter()
            .map(|r| {
                header(&format!("x-rate-limit-{}-state", r.to_ascii_lowercase())).unwrap_or("")
            })
            .collect();
        self.adjust_raw(&limits.join(","), &states.join(","), api_latency_s, now);
    }

    /// `_adjustRateLimits` on the joined `max:period:restricted` rules and their states.
    pub fn adjust_raw(&mut self, limit_str: &str, state_str: &str, api_latency_s: f64, now: f64) {
        let state: Vec<f64> = state_str
            .split(',')
            .map(|r| r.split(':').next().map_or(f64::NAN, poe_parser::js::number))
            .collect();
        let server: Vec<(u32, f64, f64)> = limit_str
            .split(',')
            .enumerate()
            .filter_map(|(idx, rule)| {
                let mut parts = rule.split(':');
                let max = parts.next()?.trim().parse::<u32>().ok()?;
                let window = poe_parser::js::number(parts.next()?) + api_latency_s;
                Some((max, window, state.get(idx).copied().unwrap_or(f64::NAN)))
            })
            .collect();

        // destroy the rules the server no longer has
        self.limiters.retain(|l| {
            server
                .iter()
                .any(|&(max, window, _)| l.is_equal_limit(max, window))
        });

        // compare client<>server state: burst when the server counted more
        for limiter in &mut self.limiters {
            let Some(&(_, _, server_state)) = server
                .iter()
                .find(|&&(max, window, _)| limiter.is_equal_limit(max, window))
            else {
                continue;
            };
            #[allow(clippy::cast_precision_loss, reason = "a few requests")]
            let delta = server_state - limiter.used(now) as f64;
            if delta > 0.0 {
                #[allow(clippy::cast_precision_loss, reason = "a few requests")]
                let n = delta.min(limiter.available(now) as f64);
                let mut i = 0.0;
                while i < n {
                    limiter.borrow(now);
                    i += 1.0;
                }
            }
        }

        // add the new rules, with the server's state
        for &(max, window, server_state) in &server {
            if self.limiters.iter().any(|l| l.is_equal_limit(max, window)) {
                continue;
            }
            let mut limiter = RateLimiter::new(max, window);
            let mut i = 0.0;
            while i < server_state {
                limiter.borrow(now);
                i += 1.0;
            }
            self.limiters.push(limiter);
        }
    }
}

/// `RateLimiter.estimateTime`: milliseconds before `count` requests can all be made.
#[must_use]
pub fn estimate_time(count: u32, limiters: &[RateLimiter], ignore_state: bool, now: f64) -> f64 {
    struct Sim {
        max: usize,
        window: f64,
        stack: Vec<f64>,
    }
    let mut sim: Vec<Sim> = limiters
        .iter()
        .map(|l| Sim {
            max: usize::try_from(l.max).unwrap_or(usize::MAX),
            window: l.window,
            stack: if ignore_state {
                Vec::new()
            } else {
                let mut s: Vec<f64> = l.stack.iter().map(|r| r - now).collect();
                s.sort_by(f64::total_cmp);
                s
            },
        })
        .collect();

    let mut total = 0.0;
    for _ in 0..count {
        while sim.iter().any(|l| l.stack.len() >= l.max) {
            let wait = sim
                .iter()
                .filter(|l| l.stack.len() >= l.max)
                .fold(0.0, |ms: f64, l| (l.stack[0] - total).max(ms));
            total += wait;
            for l in &mut sim {
                l.stack.retain(|&t| t > total);
            }
        }
        for l in &mut sim {
            l.stack.push(total + l.window * 1000.0);
        }
    }
    total
}

/// `preventQueueCreation`: refuses a search that would wait 1.5 s or more behind the limits.
///
/// # Errors
///
/// `Retry after N seconds`, with N the estimated wait.
pub fn prevent_queue_creation(
    targets: &[(u32, &EndpointLimits)],
    now: f64,
) -> Result<(), RetryAfter> {
    let estimated = targets
        .iter()
        .map(|(count, limits)| {
            let estimated = estimate_time(*count, &limits.limiters, false, now);
            let clean = estimate_time(*count, &limits.limiters, true, now);
            let blocked = limits.blocked_until.map_or(0.0, |t| (t - now).max(0.0));
            // ignore if impossible to run without queue
            #[allow(clippy::float_cmp, reason = "same simulation without state")]
            let queued = if estimated == clean { 0.0 } else { estimated };
            queued.max(blocked)
        })
        .fold(0.0, f64::max);
    if estimated >= 1500.0 {
        return Err(RetryAfter {
            seconds: (estimated / 1000.0).round(),
        });
    }
    Ok(())
}

/// A search refused because of the rate limits.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("Retry after {seconds} seconds")]
pub struct RetryAfter {
    pub seconds: f64,
}
