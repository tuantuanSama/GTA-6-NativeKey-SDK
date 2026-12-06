//! Integer event protocol shared by both version 5 exports.
//!
//! Each call is `extern "system" fn(event: u32, arg: u32) -> u32`. Arguments
//! omitted below are ignored. Unknown events return zero without side effects.

use crate::{KeyOutcome, NativeKey, Offer, Snapshot};

/// Refresh offer `arg` (zero-based slot). Returns zero.
pub const OBSERVE: u32 = 1;
/// Return the packed snapshot described by [`Snapshot::to_protocol_bits`].
pub const SNAPSHOT: u32 = 2;
/// Toggle the panel. Returns one whether opening or closing.
pub const TOGGLE_PANEL: u32 = 3;
/// Route key code `arg`. Returns zero to pass through, one through five to
/// capture for a slot, or [`ESCAPE_HANDLED`] if the panel handled Escape.
pub const KEY_DOWN: u32 = 4;
/// Report result `arg` for the pending edit. Returns zero. An exact value of
/// one ends the edit. The low byte is used as the snapshot status.
pub const REPORT_RESULT: u32 = 5;
/// Clear all state. Returns zero.
pub const RESET: u32 = 6;
/// Select offer `arg` (zero-based slot). Returns one if selection succeeds.
pub const SELECT_OFFER: u32 = 7;
/// Close the panel and clear editing state. Returns zero.
pub const CLOSE_PANEL: u32 = 8;
/// Clear editing state while leaving the panel as it was. Returns zero.
pub const CANCEL_EDIT: u32 = 9;

/// Escape key code accepted by [`KEY_DOWN`] and [`NativeKey::key_down`].
pub const ESCAPE_KEY: u32 = 0x1b;
/// [`KEY_DOWN`] reply when the panel handled Escape.
pub const ESCAPE_HANDLED: u32 = 6;
/// Panel-open flag in a packed snapshot.
pub const PANEL_OPEN: u32 = 0x400;
/// Examine offer flag in a packed snapshot.
pub const EXAMINE_OFFERED: u32 = 0x800;

impl Snapshot {
    /// Encodes the legacy snapshot layout. Bits 0–3 are offer slots 0–3,
    /// bit 11 is the Examine offer, and bit 10 indicates an open panel.
    /// With the panel open, bits 4–6 hold the edit slot plus one (zero means
    /// idle), and bits 8–9 hold the standard status code (zero means none).
    /// Wider legacy status bytes are shifted into bit 8 without masking.
    pub fn to_protocol_bits(&self) -> u32 {
        let mut bits = u32::from(self.offers & 0x0f);
        if self.is_offered(Offer::Examine) {
            bits |= EXAMINE_OFFERED;
        }
        if self.panel_open {
            bits |= PANEL_OPEN;
            if let Some(offer) = self.editing {
                bits |= (offer.slot() + 1) << 4;
            }
            if let Some(result) = self.result {
                bits |= u32::from(result.status.code()) << 8;
            }
        }
        bits
    }
}

impl NativeKey {
    /// Dispatches an integer protocol event using this instance and the host's
    /// clock. This has the same event and reply encoding as the DLL exports.
    pub fn event(&mut self, event: u32, arg: u32, now_ms: u64) -> u32 {
        match event {
            OBSERVE => {
                if let Some(offer) = Offer::from_slot(arg) {
                    self.observe(offer, now_ms);
                }
                0
            }
            SNAPSHOT => self.snapshot(now_ms).to_protocol_bits(),
            TOGGLE_PANEL => {
                self.toggle_panel();
                1
            }
            KEY_DOWN => match self.key_down(arg, now_ms) {
                KeyOutcome::PassThrough => 0,
                KeyOutcome::Capture(offer) => offer.slot() + 1,
                KeyOutcome::HandledEscape => ESCAPE_HANDLED,
            },
            REPORT_RESULT => {
                self.report_raw_result(arg, now_ms);
                0
            }
            RESET => {
                self.reset();
                0
            }
            SELECT_OFFER => u32::from(
                Offer::from_slot(arg).is_some_and(|offer| self.select_offer(offer, now_ms)),
            ),
            CLOSE_PANEL => {
                self.close_panel();
                0
            }
            CANCEL_EDIT => {
                self.cancel_edit();
                0
            }
            _ => 0,
        }
    }
}
