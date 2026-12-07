use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::time::sleep;

/// TokenBucket rate limiter ensuring API requests do not exceed provider quotas.
#[derive(Debug)]
pub struct TokenBucket {
    capacity: f64,
    tokens: Mutex<f64>,
    refill_rate: f64, // tokens per second
    last_refill: Mutex<Instant>,
}

impl TokenBucket {
    pub fn new(requests_per_second: f64) -> Self {
        let rps = if requests_per_second <= 0.0 {
            10.0
        } else {
            requests_per_second
        };
        Self {
            capacity: rps,
            tokens: Mutex::new(rps),
            refill_rate: rps,
            last_refill: Mutex::new(Instant::now()),
        }
    }

    pub async fn acquire(&self) {
        loop {
            let wait_duration = {
                let mut tokens = self.tokens.lock().unwrap();
                let mut last = self.last_refill.lock().unwrap();
                let now = Instant::now();
                let elapsed = now.duration_since(*last).as_secs_f64();
                *tokens += elapsed * self.refill_rate;
                if *tokens > self.capacity {
                    *tokens = self.capacity;
                }
                *last = now;

                if *tokens >= 1.0 {
                    *tokens -= 1.0;
                    return;
                }

                let needed = 1.0 - *tokens;
                let secs = needed / self.refill_rate;
                Duration::from_secs_f64(secs)
            };

            if wait_duration > Duration::ZERO {
                sleep(wait_duration).await;
            }
        }
    }
}

/// Circuit breaker tracking consecutive 429s and cooling down.
#[derive(Debug)]
pub struct CircuitBreaker {
    consecutive_429s: Mutex<usize>,
    cooldown_until: Mutex<Option<Instant>>,
    threshold: usize,
    cooldown_duration: Duration,
}

impl CircuitBreaker {
    pub fn new(threshold: usize, cooldown_duration: Duration) -> Self {
        Self {
            consecutive_429s: Mutex::new(0),
            cooldown_until: Mutex::new(None),
            threshold,
            cooldown_duration,
        }
    }

    pub fn allow(&self) -> bool {
        let mut cooldown = self.cooldown_until.lock().unwrap();
        if let Some(until) = *cooldown {
            if Instant::now() < until {
                return false;
            }
            *cooldown = None;
            let mut cons = self.consecutive_429s.lock().unwrap();
            *cons = 0;
        }
        true
    }

    pub fn record_429(&self) {
        let mut cons = self.consecutive_429s.lock().unwrap();
        *cons += 1;
        if *cons >= self.threshold {
            let mut cooldown = self.cooldown_until.lock().unwrap();
            *cooldown = Some(Instant::now() + self.cooldown_duration);
        }
    }

    pub fn record_success(&self) {
        let mut cons = self.consecutive_429s.lock().unwrap();
        *cons = 0;
        let mut cooldown = self.cooldown_until.lock().unwrap();
        *cooldown = None;
    }
}

/// Calculate exponential backoff capped at 5 seconds.
pub fn calculate_backoff(attempt: usize, retry_after_header: Option<&str>) -> Duration {
    let max_delay = Duration::from_secs(5);
    if let Some(header) = retry_after_header {
        if let Ok(secs) = header.trim().parse::<u64>() {
            let d = Duration::from_secs(secs);
            return d.min(max_delay);
        }
    }

    let base_ms = (1 << attempt.min(8)) * 50;
    let jitter_ms = (base_ms / 5).min(50);
    let delay = Duration::from_millis(base_ms + jitter_ms);
    delay.min(max_delay)
}
