use native_key_sdk::{EditResult, EditStatus, KeyOutcome, NativeKey, Offer, protocol::ESCAPE_KEY};

#[test]
fn observing_and_opening_do_not_capture_keys() {
    let mut sdk = NativeKey::new();
    let mut other = NativeKey::default();
    let key = u32::from(b'F');

    sdk.observe(Offer::Examine, 0);
    assert!(!sdk.select_offer(Offer::Examine, 0));
    assert!(!sdk.snapshot(0).panel_open);
    assert!(sdk.snapshot(0).is_offered(Offer::Examine));
    assert!(!other.snapshot(0).is_offered(Offer::Examine));

    assert!(sdk.toggle_panel());
    assert_eq!(
        sdk.snapshot(1).offers().collect::<Vec<_>>(),
        [Offer::Examine]
    );
    assert_eq!(sdk.key_down(key, 1), KeyOutcome::PassThrough);
    assert!(!sdk.select_offer(Offer::Context, 1));
    assert!(sdk.select_offer(Offer::Examine, 1));
    assert_eq!(sdk.key_down(key, 2), KeyOutcome::Capture(Offer::Examine));
    assert_eq!(other.key_down(key, 2), KeyOutcome::PassThrough);
}

#[test]
fn offer_ages_are_inclusive_and_selection_stays_pinned() {
    let mut sdk = NativeKey::new();
    for offer in Offer::ALL {
        sdk.observe(offer, 0);
    }
    sdk.toggle_panel();
    assert!(sdk.select_offer(Offer::Context, 1));
    let key = u32::from(b'F');

    assert_eq!(sdk.snapshot(420).offers().collect::<Vec<_>>(), Offer::ALL);
    assert_eq!(sdk.key_down(key, 420), KeyOutcome::Capture(Offer::Context));
    assert_eq!(sdk.key_down(key, 421), KeyOutcome::PassThrough);
    assert!(!sdk.select_offer(Offer::Context, 421));
    assert!(sdk.select_offer(Offer::World, 421));
    assert_eq!(sdk.key_down(key, 750), KeyOutcome::Capture(Offer::World));
    assert_eq!(sdk.key_down(key, 751), KeyOutcome::PassThrough);
    let snapshot = sdk.snapshot(751);
    assert!(snapshot.panel_open);
    assert_eq!(snapshot.offers().count(), 0);
}

#[test]
fn edit_and_result_have_independent_inclusive_deadlines() {
    let mut sdk = NativeKey::new();
    sdk.observe(Offer::World, 0);
    sdk.toggle_panel();
    assert!(sdk.select_offer(Offer::World, 0));
    for now in (500..=10_000).step_by(500) {
        sdk.observe(Offer::World, now);
        assert_eq!(sdk.snapshot(now).editing, Some(Offer::World));
    }
    assert_eq!(sdk.snapshot(10_001).editing, None);
    assert!(sdk.select_offer(Offer::World, 10_001));
    sdk.report_result(EditStatus::APPLIED, 10_001);
    let applied = Some(EditResult {
        offer: Offer::World,
        status: EditStatus::APPLIED,
    });
    for now in [10_500, 11_000, 11_500, 11_601] {
        sdk.observe(Offer::World, now);
        let snapshot = sdk.snapshot(now);
        assert_eq!(snapshot.result, applied);
        assert_eq!(snapshot.editing, None);
    }
    assert_eq!(sdk.snapshot(11_602).result, None);
}

#[test]
fn failed_results_allow_retry_and_expire_with_their_offer() {
    let mut sdk = NativeKey::new();
    sdk.observe(Offer::Enter, 0);
    sdk.toggle_panel();
    sdk.report_result(EditStatus::APPLIED, 0);
    assert_eq!(sdk.snapshot(0).result, None);

    assert!(sdk.select_offer(Offer::Enter, 1));
    sdk.report_result(EditStatus::INVALID_KEY, 2);
    assert_eq!(sdk.snapshot(2).editing, Some(Offer::Enter));
    assert_eq!(
        sdk.snapshot(2).result.unwrap().status,
        EditStatus::INVALID_KEY
    );
    sdk.report_result(EditStatus::REJECTED, 3);
    assert_eq!(
        sdk.snapshot(420).result.unwrap().status,
        EditStatus::REJECTED
    );
    let snapshot = sdk.snapshot(421);
    assert_eq!(snapshot.editing, None);
    assert_eq!(snapshot.result, None);
}

#[test]
fn escape_cancel_close_and_reset_clear_the_expected_state() {
    let mut sdk = NativeKey::new();
    sdk.observe(Offer::Exit, 0);
    assert_eq!(sdk.key_down(ESCAPE_KEY, 0), KeyOutcome::PassThrough);
    sdk.toggle_panel();
    assert!(sdk.select_offer(Offer::Exit, 1));
    sdk.report_result(EditStatus::REJECTED, 2);
    assert_eq!(sdk.key_down(ESCAPE_KEY, 3), KeyOutcome::HandledEscape);
    let snapshot = sdk.snapshot(3);
    assert!(snapshot.panel_open);
    assert_eq!(snapshot.editing, None);
    assert_eq!(snapshot.result, None);
    assert_eq!(sdk.key_down(ESCAPE_KEY, 4), KeyOutcome::HandledEscape);
    assert!(!sdk.snapshot(4).panel_open);
    assert!(sdk.snapshot(4).is_offered(Offer::Exit));

    sdk.toggle_panel();
    assert!(sdk.select_offer(Offer::Exit, 5));
    sdk.cancel_edit();
    assert!(sdk.snapshot(5).panel_open);
    assert_eq!(sdk.snapshot(5).editing, None);
    assert!(sdk.select_offer(Offer::Exit, 6));
    sdk.report_result(EditStatus::APPLIED, 6);
    sdk.close_panel();
    assert_eq!(sdk.snapshot(6).result, None);
    assert!(!sdk.snapshot(6).panel_open);

    sdk.toggle_panel();
    assert!(sdk.select_offer(Offer::Exit, 7));
    assert!(!sdk.toggle_panel());
    assert_eq!(sdk.snapshot(7).editing, None);
    sdk.reset();
    assert_eq!(sdk.snapshot(7), NativeKey::new().snapshot(7));
}

#[test]
fn maximum_timestamp_does_not_overflow_deadlines() {
    let mut sdk = NativeKey::new();
    let now = u64::MAX;
    sdk.observe(Offer::Examine, now);
    sdk.toggle_panel();
    assert!(sdk.select_offer(Offer::Examine, now));
    sdk.report_result(EditStatus::APPLIED, now);
    assert!(sdk.snapshot(now).result.is_some());
}
