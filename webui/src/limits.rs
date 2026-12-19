use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ADMIN_MAX_FAILURES: usize = 5;
const ADMIN_FAILURE_WINDOW: Duration = Duration::from_secs(60);
const LINK_MAX_STARTS: usize = 30;
const LINK_START_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Default)]
pub struct RateLimits {
    admin_failures: Arc<Mutex<VecDeque<Instant>>>,
    link_starts: Arc<Mutex<VecDeque<Instant>>>,
}

impl RateLimits {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn admin_allowed(&self) -> bool {
        allowed(&self.admin_failures, ADMIN_MAX_FAILURES, ADMIN_FAILURE_WINDOW)
    }

    pub fn record_admin_failure(&self) {
        record(&self.admin_failures);
    }

    pub fn clear_admin_failures(&self) {
        self.admin_failures.lock().unwrap().clear();
    }

    pub fn link_start_allowed(&self) -> bool {
        allowed(&self.link_starts, LINK_MAX_STARTS, LINK_START_WINDOW)
    }

    pub fn record_link_start(&self) {
        record(&self.link_starts);
    }
}

fn allowed(entries: &Arc<Mutex<VecDeque<Instant>>>, max: usize, window: Duration) -> bool {
    let now = Instant::now();
    let mut guard = entries.lock().unwrap();
    while let Some(oldest) = guard.front() {
        if now.duration_since(*oldest) >= window {
            guard.pop_front();
        } else {
            break;
        }
    }
    guard.len() < max
}

fn record(entries: &Arc<Mutex<VecDeque<Instant>>>) {
    entries.lock().unwrap().push_back(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::RateLimits;

    #[test]
    fn limits_admin_failures_and_link_starts() {
        let limits = RateLimits::new();
        for _ in 0..5 {
            assert!(limits.admin_allowed());
            limits.record_admin_failure();
        }
        assert!(!limits.admin_allowed());
        limits.clear_admin_failures();
        assert!(limits.admin_allowed());

        let links = RateLimits::new();
        for _ in 0..30 {
            assert!(links.link_start_allowed());
            links.record_link_start();
        }
        assert!(!links.link_start_allowed());
    }
}
