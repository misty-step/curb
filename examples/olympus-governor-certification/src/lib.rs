#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use curb_core::governor::GovernorEngine;
    use curb_core::governor::certification::{CERTIFICATION_VERSION, CertificationFixture};
    use curb_core::usagewatch::{Enforcer, StopResolution, StopToken};
    use serde_json::json;

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct OlympusStopToken {
        run_id: u64,
        workflow: String,
        generation: u64,
    }

    impl StopToken for OlympusStopToken {
        fn clone_token(&self) -> Box<dyn StopToken> {
            Box::new(self.clone())
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    #[derive(Default)]
    struct OlympusEnforcer {
        stopped: Mutex<Vec<OlympusStopToken>>,
        notifications: Mutex<usize>,
    }

    impl Enforcer for OlympusEnforcer {
        fn notify(&self, _title: &str, _message: &str) {
            *self.notifications.lock().unwrap() += 1;
        }

        fn stop(&self, token: &dyn StopToken, _escalate: bool) -> StopResolution {
            let Some(token) = token.as_any().downcast_ref::<OlympusStopToken>() else {
                return StopResolution::Rejected("unexpected stop token type".to_string());
            };
            self.stopped.lock().unwrap().push(token.clone());
            StopResolution::Stopped(json!({
                "action": "request_lane_stop",
                "run_id": token.run_id,
                "workflow": token.workflow,
                "generation": token.generation
            }))
        }
    }

    #[test]
    fn certifies_olympus_stop_token_and_enforcer_wiring() {
        let state = tempfile::tempdir().unwrap();
        let token = OlympusStopToken {
            run_id: 42,
            workflow: "nemesis".to_string(),
            generation: 7,
        };
        let fixture = CertificationFixture::olympus_like(state.path(), Box::new(token.clone()));
        let enforcer = OlympusEnforcer::default();
        let mut engine = GovernorEngine::new();

        let first = fixture.scan_started(&mut engine, &enforcer).unwrap();
        assert_eq!(first.policy.stop_attempted, 0);
        assert!(enforcer.stopped.lock().unwrap().is_empty());

        let second = fixture.scan_after_grace(&mut engine, &enforcer).unwrap();
        assert_eq!(second.policy.stop_completed, 1);
        assert_eq!(enforcer.stopped.lock().unwrap().as_slice(), &[token]);
        assert!(
            second
                .terminated_keys
                .contains("olympus:certification:42")
        );
        assert_eq!(CERTIFICATION_VERSION, "curb-core-policy-session-v1");
    }
}
