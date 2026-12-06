use native_key_sdk::{NativeKey, native_key_context_hotkey_v5, victory_context_hotkey_v5};

#[test]
fn integer_protocol_preserves_event_ids_flags_and_ignored_arguments() {
    let mut sdk = NativeKey::new();
    assert_eq!(sdk.event(6, 0, 0), 0);
    for slot in 0..=4 {
        assert_eq!(sdk.event(1, slot, 0), 0);
    }
    assert_eq!(sdk.event(1, u32::MAX, 0), 0);
    assert_eq!(sdk.event(2, 99, 1), 0x80f);
    assert_eq!(sdk.event(7, 4, 1), 0);
    assert_eq!(sdk.event(3, 99, 1), 1);
    assert_eq!(sdk.event(2, 0, 1), 0xc0f);
    assert_eq!(sdk.event(4, 70, 1), 0);
    assert_eq!(sdk.event(7, 5, 1), 0);
    assert_eq!(sdk.event(7, u32::MAX, 1), 0);
    for slot in 0..=4 {
        assert_eq!(sdk.event(7, slot, 2), 1);
        assert_eq!(sdk.event(4, 70, 2), slot + 1);
        assert_eq!(sdk.event(2, 0, 2), 0xc0f | ((slot + 1) << 4));
    }
    assert_eq!(sdk.event(0, 0, 2), 0);
    assert_eq!(sdk.event(u32::MAX, 0, 2), 0);
    assert_eq!(sdk.event(2, 0, 2), 0xc5f);
    assert_eq!(sdk.event(5, 2, 3), 0);
    assert_eq!(sdk.event(2, 0, 3), 0xe5f);
    assert_eq!(sdk.event(5, 1, 3), 0);
    assert_eq!(sdk.event(2, 0, 3), 0xd0f);
    assert_eq!(sdk.event(9, 9, 3), 0);
    assert_eq!(sdk.event(2, 0, 3), 0xc0f);
    assert_eq!(sdk.event(4, 0x1b, 3), 6);
    assert_eq!(sdk.event(2, 0, 3), 0x80f);
    assert_eq!(sdk.event(4, 0x1b, 3), 0);
    assert_eq!(sdk.event(3, 0, 4), 1);
    assert_eq!(sdk.event(3, 0, 4), 1);
    assert_eq!(sdk.event(8, 0, 4), 0);
    assert_eq!(sdk.event(2, 0, 4), 0x80f);
    assert_eq!(sdk.event(6, 0, 4), 0);
    assert_eq!(sdk.event(2, 0, 4), 0);
}

#[test]
fn raw_result_truncates_the_status_without_truncating_the_apply_check() {
    let mut sdk = NativeKey::new();
    sdk.event(1, 0, 0);
    sdk.event(3, 0, 0);
    sdk.event(7, 0, 0);

    assert_eq!(sdk.event(5, 0x101, 1), 0);
    assert_eq!(sdk.event(2, 0, 1), 0x511);
    assert_eq!(sdk.event(4, 70, 1), 1);
    assert_eq!(sdk.event(5, u32::MAX, 1), 0);
    assert_eq!(sdk.event(2, 0, 1), 0xff11);
    assert_eq!(sdk.event(5, 1, 1), 0);
    assert_eq!(sdk.event(2, 0, 1), 0x501);
    assert_eq!(sdk.event(4, 70, 1), 0);
}

#[test]
fn both_system_abi_exports_use_the_same_picker() {
    let primary: extern "system" fn(u32, u32) -> u32 = native_key_context_hotkey_v5;
    let legacy: extern "system" fn(u32, u32) -> u32 = victory_context_hotkey_v5;
    assert_eq!(legacy(6, 0), 0);
    assert_eq!(primary(3, 0), 1);
    assert_eq!(legacy(2, 0), 0x400);
    assert_eq!(legacy(4, 0x1b), 6);
    assert_eq!(primary(2, 0), 0);
}
