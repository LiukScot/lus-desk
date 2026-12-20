//! The one password that unlocks editing, and who has entered it.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use subtle::ConstantTimeEq;

pub const SESSION: Duration = Duration::from_secs(12 * 60 * 60);
const BLOCK: Duration = Duration::from_secs(15 * 60);
const ATTEMPTS: u32 = 5;

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No password is configured, so nobody can edit.
    Off,
    Wrong {
        left: u32,
    },
    Blocked {
        minutes: u64,
    },
}

pub struct Auth {
    password: Option<String>,
    visits: Mutex<Visits>,
}

#[derive(Default)]
struct Visits {
    /// When each session ends.
    sessions: HashMap<String, Instant>,
    errors: u32,
    blocked_until: Option<Instant>,
}

impl Auth {
    pub fn new(password: Option<String>) -> Self {
        Auth {
            password,
            visits: Mutex::default(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.password.is_some()
    }

    /// The name of a new session. The block is for everybody, not for an
    /// address: behind a proxy all the visitors have the same one.
    pub fn login(&self, given: &str, now: Instant) -> Result<String, Refusal> {
        let password = self.password.as_ref().ok_or(Refusal::Off)?;
        let mut visits = self.visits.lock().expect("visits");
        if let Some(until) = visits.blocked_until {
            if now < until {
                let minutes = (until - now).as_secs().div_ceil(60);
                return Err(Refusal::Blocked { minutes });
            }
            visits.blocked_until = None;
            visits.errors = 0;
        }
        if !bool::from(password.as_bytes().ct_eq(given.as_bytes())) {
            visits.errors += 1;
            tracing::warn!(errors = visits.errors, "[developer] Wrong password");
            if visits.errors >= ATTEMPTS {
                visits.blocked_until = Some(now + BLOCK);
                let minutes = BLOCK.as_secs() / 60;
                return Err(Refusal::Blocked { minutes });
            }
            let left = ATTEMPTS - visits.errors;
            return Err(Refusal::Wrong { left });
        }
        visits.errors = 0;
        visits.sessions.retain(|_, end| now < *end);
        let session = random();
        visits.sessions.insert(session.clone(), now + SESSION);
        Ok(session)
    }

    pub fn knows(&self, session: &str, now: Instant) -> bool {
        let visits = self.visits.lock().expect("visits");
        visits.sessions.get(session).is_some_and(|end| now < *end)
    }
}

fn random() -> String {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the system gives random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_lasts_twelve_hours() {
        let auth = Auth::new(Some("right".into()));
        let now = Instant::now();
        let session = auth.login("right", now).expect("session");
        assert!(auth.knows(&session, now + SESSION - Duration::from_secs(1)));
        assert!(!auth.knows(&session, now + SESSION));
        assert!(!auth.knows("", now));
        assert_ne!(session, auth.login("right", now).expect("another"));
    }

    #[test]
    fn five_errors_block_even_the_right_password_for_fifteen_minutes() {
        let auth = Auth::new(Some("right".into()));
        let now = Instant::now();
        for left in [4, 3, 2, 1] {
            assert_eq!(auth.login("wrong", now), Err(Refusal::Wrong { left }));
        }
        assert_eq!(auth.login("", now), Err(Refusal::Blocked { minutes: 15 }));
        let later = now + Duration::from_secs(14 * 60 + 1);
        assert_eq!(
            auth.login("right", later),
            Err(Refusal::Blocked { minutes: 1 })
        );
        assert_eq!(
            auth.login("wrong", now + BLOCK),
            Err(Refusal::Wrong { left: 4 })
        );
        assert!(auth.login("right", now + BLOCK).is_ok());
    }

    #[test]
    fn without_a_password_nobody_gets_in() {
        let auth = Auth::new(None);
        assert!(!auth.enabled());
        assert_eq!(auth.login("", Instant::now()), Err(Refusal::Off));
    }
}
