//! A host-independent context picker and hotkey editing state machine.
//!
//! Refresh offers as the host observes them, open the picker on a host-defined
//! gesture, and select a visible row before routing a key to the editor. The
//! host owns the UI, input delivery, key validation, and binding storage.
//!
//! ```
//! use native_key_sdk::{EditStatus, KeyOutcome, NativeKey, Offer};
//!
//! let mut sdk = NativeKey::new();
//! sdk.observe(Offer::Examine, 0);
//! assert!(sdk.toggle_panel());
//! assert!(sdk.select_offer(Offer::Examine, 1));
//! assert_eq!(sdk.key_down(u32::from(b'F'), 2), KeyOutcome::Capture(Offer::Examine));
//! // Apply the binding in the host, then report its outcome.
//! sdk.report_result(EditStatus::APPLIED, 2);
//! assert!(sdk.snapshot(3).editing.is_none());
//! ```
//!
//! Rust hosts can own one [`NativeKey`] per picker. Dynamic library hosts can
//! use the integer [`protocol`] via [`native_key_context_hotkey_v5`].

mod ffi;
pub mod protocol;

pub use ffi::{native_key_context_hotkey_v5, victory_context_hotkey_v5};

const SHORT_OFFER_MS: u64 = 420;
const WORLD_OFFER_MS: u64 = 750;
const EDIT_MS: u64 = 10_000;
const RESULT_MS: u64 = 1_600;

/// One of the picker's five offer slots.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum Offer {
    /// The primary context action.
    Context = 0,
    /// The enter action.
    Enter = 1,
    /// The exit action.
    Exit = 2,
    /// The world interaction action, with a longer observation window.
    World = 3,
    /// The examine action.
    Examine = 4,
}

impl Offer {
    /// All offer slots in protocol order.
    pub const ALL: [Self; 5] = [
        Self::Context,
        Self::Enter,
        Self::Exit,
        Self::World,
        Self::Examine,
    ];

    /// Converts a zero-based protocol slot to an offer.
    pub const fn from_slot(slot: u32) -> Option<Self> {
        match slot {
            0 => Some(Self::Context),
            1 => Some(Self::Enter),
            2 => Some(Self::Exit),
            3 => Some(Self::World),
            4 => Some(Self::Examine),
            _ => None,
        }
    }

    /// Returns the zero-based protocol slot.
    pub const fn slot(self) -> u32 {
        self as u32
    }

    const fn bit(self) -> u8 {
        1 << self.slot()
    }

    const fn lifetime_ms(self) -> u64 {
        match self {
            Self::World => WORLD_OFFER_MS,
            _ => SHORT_OFFER_MS,
        }
    }
}

/// A host-reported outcome for a captured key.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct EditStatus(u8);

impl EditStatus {
    /// The host applied the binding. Editing ends.
    pub const APPLIED: Self = Self(1);
    /// The host disallowed this key. Editing can continue.
    pub const INVALID_KEY: Self = Self(2);
    /// The host could not apply the binding. Editing can continue.
    pub const REJECTED: Self = Self(3);

    /// Wraps a status byte from the integer protocol.
    pub const fn from_code(code: u8) -> Self {
        Self(code)
    }

    /// Returns the status byte used by the integer protocol.
    pub const fn code(self) -> u8 {
        self.0
    }
}

/// The offer and last outcome shown in the picker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EditResult {
    /// The offer being edited when the host reported the outcome.
    pub offer: Offer,
    /// The outcome reported by the host.
    pub status: EditStatus,
}

/// The host's routing decision for a key-down event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyOutcome {
    /// Deliver the key normally.
    PassThrough,
    /// Route the key to the host's binding editor for this offer.
    Capture(Offer),
    /// The picker handled Escape by cancelling the edit or closing the panel.
    HandledEscape,
}

/// Picker state at the requested timestamp.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Snapshot {
    offers: u8,
    /// Whether the host has opened the picker.
    pub panel_open: bool,
    /// The offer currently receiving key-down events, if any.
    pub editing: Option<Offer>,
    /// The live outcome of the most recent reported edit, if any.
    pub result: Option<EditResult>,
}

impl Snapshot {
    /// Reports whether the offer is live, even if the panel is closed.
    pub const fn is_offered(&self, offer: Offer) -> bool {
        self.offers & offer.bit() != 0
    }

    /// Iterates over the live offers in protocol slot order.
    pub fn offers(&self) -> impl Iterator<Item = Offer> + '_ {
        Offer::ALL
            .into_iter()
            .filter(|&offer| self.is_offered(offer))
    }
}

/// One picker with caller-supplied time and independent state.
///
/// Supply nondecreasing millisecond timestamps from a single monotonic clock.
/// Observations expire after 420 ms (750 ms for [`Offer::World`]). A selected
/// edit lasts up to 10 seconds, and a reported result lasts up to 1.6 seconds.
/// Snapshots, row selection, and key routing check for stale state. They
/// discard edits and results if their offer is no longer live or their own
/// deadline has passed. Time windows include their last millisecond.
#[derive(Debug, Default)]
pub struct NativeKey {
    seen: [Option<u64>; Offer::ALL.len()],
    open: bool,
    edit: Option<(Offer, u64)>,
    result: Option<(EditResult, u64)>,
}

impl NativeKey {
    /// Creates a closed picker with no observations.
    pub const fn new() -> Self {
        Self {
            seen: [None; Offer::ALL.len()],
            open: false,
            edit: None,
            result: None,
        }
    }

    /// Refreshes an offer without opening the panel or starting an edit.
    pub fn observe(&mut self, offer: Offer, now_ms: u64) {
        self.seen[offer.slot() as usize] = Some(now_ms);
    }

    fn refresh(&mut self, now_ms: u64) -> u8 {
        let mut offers = 0;
        for offer in Offer::ALL {
            if self.seen[offer.slot() as usize]
                .is_some_and(|seen| now_ms.saturating_sub(seen) <= offer.lifetime_ms())
            {
                offers |= offer.bit();
            }
        }
        if self
            .edit
            .is_some_and(|(offer, until)| offers & offer.bit() == 0 || now_ms > until)
        {
            self.edit = None;
        }
        if self
            .result
            .is_some_and(|(result, until)| offers & result.offer.bit() == 0 || now_ms > until)
        {
            self.result = None;
        }
        offers
    }

    /// Returns the live offers and expires stale edit and result state.
    pub fn snapshot(&mut self, now_ms: u64) -> Snapshot {
        Snapshot {
            offers: self.refresh(now_ms),
            panel_open: self.open,
            editing: self.edit.map(|(offer, _)| offer),
            result: self.result.map(|(result, _)| result),
        }
    }

    /// Toggles the panel and returns whether it is now open.
    pub fn toggle_panel(&mut self) -> bool {
        if self.open {
            self.close_panel();
        } else {
            self.open = true;
        }
        self.open
    }

    /// Begins editing this offer if the panel is open and the offer is live.
    pub fn select_offer(&mut self, offer: Offer, now_ms: u64) -> bool {
        if !self.open || self.refresh(now_ms) & offer.bit() == 0 {
            return false;
        }
        self.edit = Some((offer, now_ms.saturating_add(EDIT_MS)));
        self.result = None;
        true
    }

    /// Routes a key-down event. The host maps Escape to [`protocol::ESCAPE_KEY`].
    ///
    /// Opening the panel alone lets ordinary keys pass through. Escape first
    /// cancels a live edit, then closes the panel on a subsequent press.
    pub fn key_down(&mut self, key_code: u32, now_ms: u64) -> KeyOutcome {
        if !self.open {
            return KeyOutcome::PassThrough;
        }
        self.refresh(now_ms);
        if key_code == protocol::ESCAPE_KEY {
            if self.edit.is_some() {
                self.cancel_edit();
            } else {
                self.close_panel();
            }
            return KeyOutcome::HandledEscape;
        }
        self.edit.map_or(KeyOutcome::PassThrough, |(offer, _)| {
            KeyOutcome::Capture(offer)
        })
    }

    /// Records the host's outcome immediately after it handles a captured key.
    ///
    /// The result is ignored if there is no pending edit. As in the integer
    /// protocol, reporting does not run the expiration checks by itself.
    pub fn report_result(&mut self, status: EditStatus, now_ms: u64) {
        self.report_raw_result(u32::from(status.code()), now_ms);
    }

    fn report_raw_result(&mut self, code: u32, now_ms: u64) {
        if let Some((offer, _)) = self.edit {
            if code == u32::from(EditStatus::APPLIED.code()) {
                self.edit = None;
            }
            // The protocol compares the full argument before storing its low byte.
            let status = EditStatus::from_code(code as u8);
            self.result = Some((
                EditResult { offer, status },
                now_ms.saturating_add(RESULT_MS),
            ));
        }
    }

    /// Closes the panel and clears the edit and result, retaining observations.
    pub fn close_panel(&mut self) {
        self.open = false;
        self.cancel_edit();
    }

    /// Clears the edit and result, retaining panel state and observations.
    pub fn cancel_edit(&mut self) {
        self.edit = None;
        self.result = None;
    }

    /// Clears all state, including observations.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}
