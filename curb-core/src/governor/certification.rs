use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{DateTime, TimeZone, Utc};

use super::{GovernorEngine, GovernorReport};
use crate::config::{Config, HumanDuration, Mode};
use crate::usagewatch::{AgentTarget, Enforcer, PolicySession, StopToken, UsageWatchError};

/// Version label embedders can print in certification output.
pub const CERTIFICATION_VERSION: &str = "curb-core-policy-session-v1";

/// A deterministic policy scenario for external embedders.
///
/// The embedder supplies its own opaque [`StopToken`] and [`Enforcer`]. The
/// fixture supplies a high-spend, Olympus-shaped [`PolicySession`] with no
/// local PID so the test proves the external stop token is carried through
/// Curb's grace lifecycle and returned to the embedder's enforcer.
#[derive(Debug)]
pub struct CertificationFixture {
    cfg: Config,
    session: PolicySession,
    started_at: DateTime<Utc>,
    after_grace_at: DateTime<Utc>,
}

impl CertificationFixture {
    pub fn olympus_like(state_dir: impl Into<PathBuf>, stop_token: Box<dyn StopToken>) -> Self {
        let started_at = Utc.with_ymd_and_hms(2026, 6, 2, 12, 0, 0).unwrap();
        let after_grace_at = started_at + chrono::Duration::seconds(6);
        let mut cfg = Config::local_default(Mode::Enforcement, state_dir.into());
        cfg.usage.warn_turn_tokens = 10;
        cfg.usage.kill_turn_tokens = 20;
        cfg.usage.grace_period = HumanDuration::seconds(5);
        cfg.usage.window = HumanDuration::seconds(300);
        cfg.alerts.local_notifications = false;
        Self {
            cfg,
            session: PolicySession {
                key: "olympus:certification:42".to_string(),
                id: "42".to_string(),
                provider: "olympus".to_string(),
                cwd: Some(PathBuf::from("/workspace/repo")),
                models: BTreeSet::from(["certification-model".to_string()]),
                last: Some(started_at),
                last_usage: Some(started_at),
                calls: 3,
                latest_turn_tokens: 30,
                latest_spent_tokens: 30,
                window_spent_tokens: 30,
                total_tokens: 90,
                acknowledged: false,
                target: AgentTarget {
                    matched: true,
                    agent_id: Some("olympus-certification-lane".to_string()),
                    can_terminate: true,
                    supervised: false,
                    pid: None,
                    score: 100,
                    reason: "olympus-certification-stop-token".to_string(),
                    stop_token: Some(stop_token),
                },
            },
            started_at,
            after_grace_at,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn session(&self) -> &PolicySession {
        &self.session
    }

    pub fn started_at(&self) -> DateTime<Utc> {
        self.started_at
    }

    pub fn after_grace_at(&self) -> DateTime<Utc> {
        self.after_grace_at
    }

    pub fn scan_started<E: Enforcer>(
        &self,
        engine: &mut GovernorEngine,
        enforcer: &E,
    ) -> Result<GovernorReport, UsageWatchError> {
        engine.scan(
            &self.cfg,
            std::slice::from_ref(&self.session),
            enforcer,
            self.started_at,
        )
    }

    pub fn scan_after_grace<E: Enforcer>(
        &self,
        engine: &mut GovernorEngine,
        enforcer: &E,
    ) -> Result<GovernorReport, UsageWatchError> {
        engine.scan(
            &self.cfg,
            std::slice::from_ref(&self.session),
            enforcer,
            self.after_grace_at,
        )
    }
}
