use proptest::prelude::*;

use multiclock_rs::core::config::{ApiKey, Config};
use multiclock_rs::core::model::{
    earned_amount, format_duration, format_tray_elapsed, percent_encode_query,
    resolve_timer_prefix, PollMode, Timer,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn earned_amount_is_non_negative_and_monotonic_in_time(
        rate in 0.0f64..10_000.0,
        t1 in 0i64..100_000,
        dt in 0i64..100_000,
    ) {
        let a1 = earned_amount(rate, t1);
        let a2 = earned_amount(rate, t1 + dt);
        prop_assert!(a1 >= 0.0 && a1.is_finite());
        prop_assert!(a2 >= a1);
    }

    #[test]
    fn duration_formatters_never_panic_on_any_i64(sec in any::<i64>()) {
        let d1 = format_duration(sec);
        let d2 = format_tray_elapsed(sec);
        prop_assert!(!d1.is_empty());
        prop_assert!(!d2.is_empty());
    }

    #[test]
    fn config_never_leaks_api_key_in_debug(secret in "[A-Za-z0-9_\\-]{8,64}") {
        if let Some(key) = ApiKey::parse(&secret) {
            let cfg = Config {
                base_url: "https://clock.example.com".to_string(),
                api_key: Some(key),
            };
            let dbg = format!("{cfg:?}");
            prop_assert!(!dbg.contains(&secret));
        }
    }

    #[test]
    fn config_file_parser_never_panics(raw in ".*") {
        let _ = Config::parse_file_content(&raw);
    }

    #[test]
    fn query_encoder_produces_safe_ascii(raw in ".*") {
        let encoded = percent_encode_query(&raw);
        prop_assert!(encoded.bytes().all(|b| b.is_ascii_graphic()));
        prop_assert!(!encoded.contains('&') && !encoded.contains('=') && !encoded.contains('?'));
    }

    #[test]
    fn prefix_resolver_returns_unique_match_or_error(
        ids in prop::collection::vec("[a-f0-9]{8,16}", 0..10),
        prefix in "[a-f0-9]{1,8}",
    ) {
        let timers: Vec<Timer> = ids
            .iter()
            .map(|id| Timer {
                timer_id: id.clone(),
                client_name: "Acme".to_string(),
                task_description: "Task".to_string(),
                status: "running".to_string(),
                started_at: String::new(),
                elapsed_seconds: 0,
                hourly_rate: None,
                amount_so_far: 0.0,
                notes: None,
            })
            .collect();
        let expected_matches: Vec<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| id.starts_with(&prefix))
            .collect();
        let res = resolve_timer_prefix(&timers, &prefix);
        if expected_matches.len() == 1 {
            prop_assert_eq!(res.unwrap(), expected_matches[0]);
        } else {
            prop_assert!(res.is_err());
        }
    }
}

#[test]
fn exhaustive_power_poll_mode_stops_when_display_off_or_suspended() {
    for display_on in [false, true] {
        for system_awake in [false, true] {
            for popup_visible in [false, true] {
                for on_battery in [false, true] {
                    let mode =
                        PollMode::resolve(display_on, system_awake, popup_visible, on_battery);
                    if !display_on || !system_awake {
                        assert_eq!(mode, PollMode::Suspended);
                        assert_eq!(mode.interval_and_tolerance_ms(), None);
                    } else if popup_visible {
                        assert_eq!(mode, PollMode::ActivePopup);
                        assert_eq!(mode.interval_and_tolerance_ms(), Some((5_000, 1_000)));
                    } else if on_battery {
                        assert_eq!(mode, PollMode::IdleBattery);
                        assert_eq!(mode.interval_and_tolerance_ms(), Some((300_000, 5_000)));
                    } else {
                        assert_eq!(mode, PollMode::IdleAc);
                        assert_eq!(mode.interval_and_tolerance_ms(), Some((60_000, 5_000)));
                    }
                }
            }
        }
    }
}
