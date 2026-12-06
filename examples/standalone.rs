use native_key_sdk::{EditStatus, KeyOutcome, NativeKey, Offer};

fn main() {
    let mut picker = NativeKey::new();
    let mut binding = u32::from(b'E');

    // The host supplies observations and timestamps from its own clock.
    picker.observe(Offer::Examine, 0);
    if picker.toggle_panel() {
        for offer in picker.snapshot(1).offers() {
            println!("Available offer: {offer:?}");
        }
    }

    // In a real host, the UI sends this when the user selects a visible row.
    if picker.select_offer(Offer::Examine, 2) {
        let key = u32::from(b'F');
        if let KeyOutcome::Capture(Offer::Examine) = picker.key_down(key, 3) {
            // The host owns validation and storage.
            binding = key;
            picker.report_result(EditStatus::APPLIED, 3);
        }
    }

    let snapshot = picker.snapshot(4);
    println!("Examine key code: {binding}");
    println!("Picker snapshot: {snapshot:?}");
}
