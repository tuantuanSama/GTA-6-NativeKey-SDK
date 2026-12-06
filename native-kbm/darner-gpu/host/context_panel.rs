//! Workbench views, drawn at the swap chain's output resolution.
use super::{Host, HostList, menu::focused, kbm_buffers::{Buffers, UPLOADS, colours}, workbench_text, workbench_art};
use darner_core::{context_hotkey::{self as hot, PANEL_OPEN, PANEL_RIM, PANEL_ROWS, LINE_H, PanelLayout}, context_ui::{self, Entry, Layer, Nav, Page, Seat, Target}, drive_keys, native_keys, reviewed_keys, wheel_keys, script_hud};
use windows::Win32::Graphics::{Direct3D12::ID3D12Resource, Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB}};
use std::sync::OnceLock;

const W: u32 = 648;
const H: u32 = PANEL_ROWS as u32 * LINE_H + 2 * PANEL_RIM;
const LABELS: [&str; 5] = ["Interact", "Enter Vehicle", "Exit Vehicle", "Context Interaction", "Inspect"];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Style { Title, Tabs, Tag, Item, Quiet, Caps, Primary, Footer }
#[derive(Clone, Eq, PartialEq)]
pub(super) struct Row {
    pub text: String,
    pub right: String,
    pub caps: Vec<String>,
    pub style: Style,
    pub selected: bool,
    pub target: Target,
}
impl Row {
    fn new(text: impl Into<String>, style: Style, target: Target) -> Self {
        Self { text: text.into(), right: String::new(), caps: Vec::new(), style, selected: false, target }
    }
    fn right(mut self, text: impl Into<String>) -> Self { self.right = text.into(); self }
    fn caps(mut self, caps: Vec<String>) -> Self { self.caps = caps; self }
}

#[derive(Default)]
pub(super) struct ContextPanel { rows: Vec<Row>, buffers: Option<Buffers> }

struct Category { name: &'static str, actions: Vec<u32> }
fn categories() -> &'static [Category] {
    static CATS: OnceLock<Vec<Category>> = OnceLock::new();
    CATS.get_or_init(|| {
        let mut groups = std::collections::BTreeMap::<&str, Vec<_>>::new();
        if let Some(catalog) = hot::catalog() {
            for (&hash, item) in catalog { groups.entry(item.category.as_str()).or_default().push(hash); }
        }
        groups.into_iter().map(|(name, mut actions)| {
            actions.sort_by_key(|action| hot::action_info(*action).map(|i| i.name.as_str()));
            Category {name, actions}
        }).collect()
    })
}
fn shorten(value: &str, count: usize) -> String {
    let mut iter = value.chars();
    let mut out: String = iter.by_ref().take(count).collect();
    if iter.next().is_some() { out.push('…'); }
    out
}
// Localise presentation only; raw labels remain available to input routing.
fn workbench_prompt_label(label: &str, fallback: &str) -> String {
    let mut visible = String::new();
    let mut pieces = label.split('~');
    if let Some(first) = pieces.next() { visible.push_str(first); }
    while let Some(tag) = pieces.next() {
        if tag.eq_ignore_ascii_case("n") { visible.push(' '); }
        if let Some(text) = pieces.next() { visible.push_str(text); }
    }
    let visible = visible.trim();
    let normalized = visible.to_ascii_lowercase();
    match normalized.as_str() {
        "close" | "\u{5173}\u{95ed}" => "Close",
        "open" | "\u{6253}\u{5f00}" => "Open",
        "drink" | "\u{996e}\u{7528}" => "Drink",
        "put down" | "put_down" | "drop" | "\u{653e}\u{4e0b}" => "Put Down",
        "pick up" | "pick_up" | "\u{62fe}\u{53d6}" => "Pick Up",
        "fridge" | "refrigerator" | "\u{51b0}\u{7bb1}" => "Fridge",
        // Ordinary game text is readable. Names containing only token characters are not.
        _ if visible.is_empty() || visible.contains('_') => fallback,
        _ => visible,
    }.to_owned()
}
fn seat_info(seat: Seat) -> (&'static str, &'static str) {
    match seat {
        Seat::Foot => ("On Foot", "On Foot / Exploration and Movement"),
        Seat::Driver => ("Driving", "Vehicle / Road"),
        Seat::Passenger => ("Passenger", "Vehicle / General and Passenger Controls"),
        Seat::Cycle => ("Cycling", "Vehicle / Road"),
        Seat::Air => ("Piloting", "Vehicle / Air"),
        Seat::Parachute => ("Parachuting", "Special States / Parachuting, Downed, Animals and Multiplayer"),
        Seat::Swim => ("Swimming", "On Foot / Swimming"),
        Seat::Unknown => ("Unknown State", ""),
    }
}
fn layer_label(layer: Layer) -> Option<&'static str> {
    Some(match layer {
        Layer::Pause => "Pause Menu", Layer::Map => "Map", Layer::Settings => "Game Settings",
        Layer::Saves => "Save / Load", Layer::Photo => "Photo Mode", Layer::Shop => "Shop",
        Layer::Phone => "Phone", Layer::Scanner => "Phone Scanner", Layer::Wheel => "Equipment Wheel",
        Layer::Radio => "Vehicle Radio Wheel", Layer::Trunk => "Trunk Inventory", _ => return None,
    })
}

#[derive(Clone, Copy)]
struct Guide { id: u8, title: &'static str, keys: &'static [&'static str], notes: &'static str }
const CONFIRM: Guide = Guide {id: 0, title: "Confirm / Select", keys: &["Enter"], notes: "Native menu confirm key"};
const TOUCH: Guide = Guide {id: 1, title: "Confirm / Select", keys: &["Space"], notes: "Phone and shop menus use a separate confirm binding"};
const BACK: Guide = Guide {id: 2, title: "Back", keys: &["Ctrl"], notes: "Native menu back key"};
const PHONE_X: Guide = Guide {id: 3, title: "Phone Options", keys: &["X"], notes: "Available when options are shown"};
const PHONE_R: Guide = Guide {id: 4, title: "Additional Phone Options", keys: &["R"], notes: "Available when additional options are shown"};
const MAP: Guide = Guide {id: 5, title: "Map Controls", keys: &[], notes: "The map has its own confirm binding"};
const LIFT: Guide = Guide {id: 6, title: "Workout / Two-Key Reference", keys: &["J", "K"], notes: "Check the HUD for equipment-specific controls"};
const QUIT: Guide = Guide {id: 7, title: "Minigames / Exit Reference", keys: &[], notes: "Exit reference. The key to leave equipment is unverified."};
const PHOTO: Guide = Guide {id: 8, title: "Photo Mode Controls", keys: &[], notes: "This menu has no verified shared key"};
const SCAN: Guide = Guide {id: 9, title: "Scanner Controls", keys: &[], notes: "The scanner has its own confirm binding"};
const WHEEL: Guide = Guide {id: 10, title: "Equipment Wheel", keys: &["Tab"], notes: "Hold to open the equipment wheel. Release to close it."};
const RADIO: Guide = Guide {id: 11, title: "Vehicle Radio Wheel", keys: &[], notes: "Radio wheel detected. Its keycap is unverified."};
const TRUNK: Guide = Guide {id: 12, title: "Trunk Item Actions", keys: &[], notes: "The trunk has its own inventory page"};
const GUIDES: [Guide; 13] = [CONFIRM, TOUCH, BACK, PHONE_X, PHONE_R, MAP, LIFT, QUIT, PHOTO, SCAN, WHEEL, RADIO, TRUNK];
fn menu_guides(layer: Layer) -> &'static [Guide] {
    match layer {
        Layer::Map => &[MAP], Layer::Photo => &[PHOTO], Layer::Scanner => &[SCAN],
        Layer::Phone => &[TOUCH, BACK, PHONE_X, PHONE_R], Layer::Shop => &[TOUCH, BACK],
        Layer::Pause | Layer::Settings | Layer::Saves => &[CONFIRM, BACK],
        Layer::Wheel => &[WHEEL], Layer::Radio => &[RADIO], Layer::Trunk => &[TRUNK], _ => &[],
    }
}
impl Guide {
    fn row(self) -> Row {
        Row::new(self.title, Style::Item, Target::Detail(Entry::Guide(self.id)))
            .caps(self.keys.iter().map(|&s| s.to_owned()).collect()).right("Guide")
    }
}

fn slot_for(hash: u32) -> Option<u8> {
    Some(match hash {
        0xb73bca77 => 0, // the named context action in the verified native profile
        0xcefd9220 => 1,
        0xfefab9b4 => 2,
        0xf2bb78bb => 3,
        0x465e9946 => 4,
        _ => return None,
    })
}

fn hud_caps(prompt: script_hud::Prompt) -> Vec<String> {
    let mut caps = Vec::new();
    for id in prompt.glyphs {
        if let Some(label) = script_hud::cap(id) && !caps.iter().any(|value| value == label) { caps.push(label.to_owned()); }
    }
    caps
}

struct View {
    nav: Nav,
    state: u32,
    offers: u32,
    keys: [u8; 5],
    road: [u8; 4],
    reviewed: Option<[u8; 2]>,
    reviewed_offers: [bool; 2],
    wheel: Option<[u8; 2]>,
    wheel_offers: [bool; 2],
    wheel_pending: bool,
    wheel_save: wheel_keys::SaveStatus,
    pending: bool,
    seen: [Option<hot::SeenPrompt>; 4],
    seat: Seat,
    layer: Layer,
    workout: u8,
    hud: [Option<script_hud::Prompt>;8],
}
impl View {
    fn live_label(&self, slot: u8) -> String {
        if slot == 3 && let Some(p) = self.seen.iter().flatten().find(|p| p.action_hash() == 0xf2bb78bb
            || (p.action_hash() == 0 && matches!(p.label(), "Close" | "\u{5173}\u{95ed}")))
            && !p.label().is_empty() { return workbench_prompt_label(p.label(), "Context Interaction"); }
        LABELS.get(slot as usize).copied().unwrap_or("Unknown Action").to_owned()
    }
    fn keycap(&self, slot: u8) -> Vec<String> {
        let vk = self.keys.get(slot as usize).copied().unwrap_or(0);
        if vk == 0 { vec![] } else { vec![char::from(vk).to_string()] }
    }
    fn detail_road(&self, out: &mut Vec<Row>, slot: u8, title: Option<&str>) {
        let index = slot as usize;
        let active = self.seat == Seat::Driver;
        let edit = context_ui::drive_capture() == Some(slot);
        let key = drive_keys::cap(self.road[index]);
        out.push(Row::new("Vehicle / Road", Style::Tag, Target::None).right(if active { "Driving" } else { "Action Details" }));
        out.push(Row::new(title.unwrap_or(drive_keys::NAMES[index]), Style::Item, Target::None));
        out.push(Row::new("Separate driving binding. On-foot controls are unaffected.", Style::Quiet, Target::None));
        out.push(Row::new("Current Key", Style::Caps, Target::None).caps(vec![key]));
        if active {
            out.push(Row::new(if edit { "Waiting for a new key" } else { "Remap" }, Style::Primary, Target::DriveEdit(slot)).right("Enter"));
        } else { out.push(Row::new("Sit in the driver's seat to remap this action", Style::Quiet, Target::None)); }
        let hint = match (edit, context_ui::drive_result(), self.pending) {
            (true, 2, _) => "Key unavailable. Try E G J K L N U",
            (true, 3, _) => "Conflicts with another binding",
            (true, _, _) => "Press the default key or E G J K L N U",
            (false, 1, true) => "Release the key to apply it",
            (false, 1, false) => "New key applied",
            _ => "Select Remap to capture a new key",
        };
        out.push(Row::new(hint, Style::Quiet, Target::None));
        out.push(Row::new("Back to List", Style::Item, Target::Back).right("← / Backspace"));
    }
    fn detail_reviewed(&self, out: &mut Vec<Row>, slot: u8, key: u8, item: Option<&hot::ActionInfo>) {
        let active = self.reviewed_offers[usize::from(slot)];
        let edit = active && context_ui::reviewed_capture() == Some(slot);
        let fallback = ["Close Trunk", "Store in Trunk"][usize::from(slot)];
        out.push(Row::new("Vehicle / Trunk", Style::Tag, Target::None).right(if active { "Remapping Available" } else { "Default Layout" }));
        out.push(Row::new(item.map_or(fallback, |i| i.name.as_str()), Style::Item, Target::None));
        out.push(Row::new("", Style::Quiet, Target::None));
        out.push(Row::new("Current Key", Style::Caps, Target::None).caps(vec![drive_keys::cap(key)]));
        if active {
            out.push(Row::new(if edit { "Waiting for a new key" } else { "Remap" }, Style::Primary, Target::ReviewedEdit(slot)));
        } else {
            out.push(Row::new("Interaction not detected", Style::Quiet, Target::None));
        }
        let hint = match (edit, context_ui::reviewed_result(), self.pending) {
            (true, 2, _) => "Key Unavailable",
            (true, 3, _) => "Conflicts with another binding",
            (true, _, _) if slot == 0 => "B / J / K / L",
            (true, _, _) => "P / J / K / L",
            (false, 1, true) => "Waiting for key release",
            (false, 1, false) => "New key applied",
            _ => "",
        };
        out.push(Row::new(hint, Style::Quiet, Target::None));
        out.push(Row::new("Back to List", Style::Item, Target::Back));
    }
    fn wheel_save_hint(&self) -> &'static str {
        use wheel_keys::SaveStatus;
        match (self.wheel_pending, self.wheel_save) {
            (_, SaveStatus::Unchanged) => "",
            (true, SaveStatus::Saving) => "Release the key to apply it. Saving...",
            (true, SaveStatus::Saved) => "Saved. Release the key to apply it.",
            (true, SaveStatus::Failed) => "Release the key to apply it for this session",
            (false, SaveStatus::Saving) => "Applied for this session. Saving...",
            (false, SaveStatus::Saved) => "New key applied and saved",
            (false, SaveStatus::Failed) => "Applied for this session only",
        }
    }
    fn detail_wheel(&self, out: &mut Vec<Row>, slot: u8, key: u8) {
        let active = self.layer == Layer::Wheel && self.wheel_offers[usize::from(slot)];
        let edit = active && context_ui::wheel_capture() == Some(slot);
        let hash = wheel_keys::ACTIONS[usize::from(slot)];
        let fallback = ["Toggle Suppressor", "Toggle Detailed Stats"][usize::from(slot)];
        out.push(Row::new("Equipment Wheel", Style::Tag, Target::None).right(if active { "Remapping Available" } else { "Action Details" }));
        out.push(Row::new(hot::action_info(hash).map_or(fallback, |i| i.name.as_str()), Style::Item, Target::None));
        out.push(Row::new("Context-Specific Binding", Style::Quiet, Target::None));
        out.push(Row::new("Current Key", Style::Caps, Target::None).caps(vec![drive_keys::cap(key)]));
        if active {
            out.push(Row::new(if edit { "Waiting for a new key" } else { "Remap" }, Style::Primary, Target::WheelEdit(slot)).right("Enter"));
        } else {
            out.push(Row::new("Remap when this action appears in the wheel", Style::Quiet, Target::None));
        }
        let hint = match (edit, context_ui::wheel_result(), self.wheel_pending) {
            (true, 2, _) => "Key unavailable. Use one of the keys below.",
            (true, 3, _) => "Conflicts with another binding",
            (true, _, _) if slot == 0 => "Default U, or J / K / L / N",
            (true, _, _) => "Default V, or M / N / T / Z",
            (false, _, _) if self.wheel_save != wheel_keys::SaveStatus::Unchanged => self.wheel_save_hint(),
            (false, 1, true) => "Release the key to apply it",
            (false, 1, false) => "New key applied",
            _ => "Select Remap to capture a new key",
        };
        out.push(Row::new(hint, Style::Quiet, Target::None));
        out.push(Row::new("Back to List", Style::Item, Target::Back).right("← / Backspace"));
    }
    fn detail(&self, out: &mut Vec<Row>, entry: Entry) {
        let hash = match entry { Entry::Catalog(h) => h, Entry::Seen(p) => p.action_hash(), Entry::Hud(p) => p.id, _ => 0 };
        if let (Some(keys), Some(slot)) = (self.wheel, wheel_keys::action_slot(hash)) {
            self.detail_wheel(out, slot, keys[usize::from(slot)]);
            return;
        }
        if let Entry::Hud(prompt) = entry {
            let info = script_hud::action(prompt.id);
            let source = match prompt.route { script_hud::Route::Text => "Script Prompt", script_hud::Route::Meter => "Script Gauge" };
            out.push(Row::new(info.map_or(source, |i| i.family.as_str()), Style::Tag, Target::None).right(source));
            out.push(Row::new(shorten(info.map_or("Unnamed Prompt", |i| i.name.as_str()), 24), Style::Item, Target::None));
            out.push(Row::new(format!("Action {:08x} / Most recent prompt", prompt.id), Style::Quiet, Target::None));
            let caps = hud_caps(prompt);
            out.push(Row::new(if caps.is_empty() { "Unverified Keycap" } else { "Prompt Key" }, Style::Caps, Target::None).caps(caps));
            out.push(Row::new("Remapping is unavailable for this prompt", Style::Quiet, Target::None));
            out.push(Row::new("A tutorial prompt can appear outside its activity", Style::Quiet, Target::None));
            out.push(Row::new("Back to List", Style::Item, Target::Back).right("← / Backspace"));
            return;
        }
        if let Entry::Guide(id) = entry {
            let guide = GUIDES[id as usize];
            out.push(Row::new("Context Control Guide", Style::Tag, Target::None).right("Read-Only Reference"));
            out.push(Row::new(guide.title, Style::Item, Target::None));
            out.push(Row::new(guide.notes, Style::Quiet, Target::None));
            out.push(Row::new(if guide.keys.is_empty() { "Unverified Binding" } else { "Key Reference" }, Style::Caps, Target::None)
                .caps(guide.keys.iter().map(|&s| s.to_owned()).collect()));
            out.push(Row::new("Remapping is unavailable for this action", Style::Quiet, Target::None));
            out.push(Row::new("", Style::Quiet, Target::None));
            out.push(Row::new("Back to List", Style::Item, Target::Back).right("← / Backspace"));
            return;
        }
        if let Entry::Drive(slot) = entry { self.detail_road(out, slot, None); return; }
        let hash = match entry { Entry::Catalog(h) => h, Entry::Seen(p) => p.action_hash(), _ => 0 };
        if let (Some(keys), Some(slot)) = (self.reviewed, reviewed_keys::action_slot(hash)) {
            self.detail_reviewed(out, slot, keys[usize::from(slot)], hot::action_info(hash));
            return;
        }
        if let Some(slot) = drive_keys::action_slot(hash) {
            self.detail_road(out, slot, hot::action_info(hash).map(|i| i.name.as_str()));
            return;
        }
        let (name, subtitle, caps, slot) = match entry {
            Entry::Drive(_) | Entry::Guide(_) | Entry::Hud(_) => unreachable!(),
            Entry::Live(slot) => (self.live_label(slot).to_owned(), "Native Interaction / Current Binding".into(), self.keycap(slot), Some(slot)),
            Entry::Seen(prompt) => {
                let info = hot::action_info(prompt.action_hash());
                let slot = slot_for(prompt.action_hash());
                let name = workbench_prompt_label(prompt.label(), prompt.description().unwrap_or("Unknown Action"));
                let caps = slot.map(|i| self.keycap(i)).unwrap_or_else(|| info.map(|i| i.caps.clone()).unwrap_or_default());
                (name.to_owned(), prompt.category().unwrap_or("Game Prompt / Current State").to_owned(), caps, slot)
            }
            Entry::Catalog(action) => {
                let info = hot::action_info(action);
                let slot = slot_for(action);
                let caps = slot.map(|i| self.keycap(i)).unwrap_or_else(|| info.map(|i| i.caps.clone()).unwrap_or_default());
                (info.map_or("Unknown Action", |i| i.name.as_str()).to_owned(), info.map_or("Action Catalog", |i| i.category.as_str()).to_owned(), caps, slot)
            }
        };
        let live = slot.filter(|&i| self.offers & (1 << i) != 0);
        let edit = ((self.state >> 4) & 7).checked_sub(1).map(|i| i as u8);
        let result = (self.state >> 8) & 3;
        out.push(Row::new(subtitle, Style::Tag, Target::None).right(if live.is_some() { "Available Now" } else { "Action Details" }));
        out.push(Row::new(shorten(&name, 26), Style::Item, Target::None));
        let remainder: String = name.chars().skip(26).take(26).collect();
        out.push(Row::new(remainder, Style::Quiet, Target::None));
        let cap_label = if caps.is_empty() { "Current binding is unverified" } else if slot.is_some() { "Current Key" }
            else if caps.iter().all(|cap| cap.starts_with("Pad ")) { "Controller reference. No verified keyboard or mouse binding." } else { "Default Layout Reference" };
        out.push(Row::new(cap_label, Style::Caps, Target::None).caps(caps));
        if let Some(index) = live {
            out.push(Row::new(if edit == Some(index) { "Waiting for a new key" } else { "Remap" }, Style::Primary, Target::Edit(index)).right("Enter"));
        } else {
            out.push(Row::new(if slot.is_some() { "Action currently unavailable" } else { "Remapping is unavailable for this action" }, Style::Quiet, Target::None));
        }
        let hint = match (edit, result, self.pending) {
            (Some(_), 2, _) => "Key unavailable. Try another.",
            (Some(_), 3, _) => "Conflicts with another action's binding",
            (Some(4), _, _) => "Press a new key: F E G I J K L N U",
            (Some(_), _, _) => "Press a new key: F E G J K L N U",
            (None, 1, true) => "Release the key to apply it",
            (None, 1, false) => "New key applied",
            _ => "Select Remap to capture a new key",
        };
        out.push(Row::new(hint, Style::Quiet, Target::None));
        out.push(Row::new("Back to List", Style::Item, Target::Back).right("← / Backspace"));
    }
    fn current_entries(&self) -> Vec<Row> {
        let mut out: Vec<Row> = menu_guides(self.layer).iter().map(|&guide| guide.row()).collect();
        if let Some(keys) = self.wheel {
            for (slot, &key) in keys.iter().enumerate().filter(|(slot, _)| self.wheel_offers[*slot]) {
                let hash = wheel_keys::ACTIONS[slot];
                let fallback = ["Toggle Suppressor", "Toggle Detailed Stats"][slot];
                let title = hot::action_info(hash).map_or(fallback, |i| i.name.as_str());
                out.push(Row::new(shorten(title, 18), Style::Item, Target::Detail(Entry::Catalog(hash)))
                    .caps(vec![drive_keys::cap(key)]).right("Details"));
            }
        }
        if let Some(keys) = self.reviewed {
            for (slot, &key) in keys.iter().enumerate().filter(|(slot, _)| self.reviewed_offers[*slot]) {
                let hash = reviewed_keys::ACTIONS[slot];
                let title = hot::action_info(hash).map_or(["Close Trunk", "Store in Trunk"][slot], |i| i.name.as_str());
                out.push(Row::new(shorten(title, 18), Style::Item, Target::Detail(Entry::Catalog(hash)))
                    .caps(vec![drive_keys::cap(key)]).right("Details"));
            }
        }
        if matches!(self.layer, Layer::Play | Layer::Unknown) && self.workout != 0 {
            if self.workout == 3 {
                let action = 0xe9094ba0;
                // The installed catalog supplies its actual fixed key; older
                // profiles must not inherit a key from a newer binding file.
                let caps = hot::action_info(action).map(|info| info.caps.clone()).unwrap_or_default();
                out.push(Row::new("Stand Up / Exit (Script Mapping)", Style::Item, Target::Detail(Entry::Catalog(action)))
                    .caps(caps).right("Configuration Reference"));
                out.push(LIFT.row());
            } else {
                out.extend([LIFT.row(), QUIT.row()]);
            }
        }
        if layer_label(self.layer).is_some() && !matches!(self.layer, Layer::Wheel | Layer::Radio) { return out; }
        for slot in 0u8..5 {
            if self.offers & (1 << slot) == 0 { continue; }
            out.push(Row::new(shorten(&self.live_label(slot), 19), Style::Item, Target::Detail(Entry::Live(slot)))
                .caps(self.keycap(slot)).right("Details"));
        }
        if self.seat == Seat::Driver {
            for (i, &name) in drive_keys::NAMES.iter().enumerate() {
                out.push(Row::new(name, Style::Item, Target::Detail(Entry::Drive(i as u8)))
                    .caps(vec![drive_keys::cap(self.road[i])]).right("Details"));
            }
        }
        for &prompt in self.hud.iter().flatten() {
            if self.wheel.is_some() && wheel_keys::action_slot(prompt.id)
                .is_some_and(|i| self.wheel_offers[usize::from(i)]) { continue; }
            let duplicate = prompt.route == script_hud::Route::Text && self.hud.iter().flatten()
                .any(|p| p.id == prompt.id && p.route == script_hud::Route::Meter);
            if duplicate { continue; }
            let name = script_hud::action(prompt.id).map_or("Unnamed Gauge Prompt", |i| i.name.as_str());
            out.push(Row::new(shorten(name, 17), Style::Item, Target::Detail(Entry::Hud(prompt)))
                .caps(hud_caps(prompt)).right(match prompt.route {script_hud::Route::Text => "Script Prompt", script_hud::Route::Meter => "Script Gauge"}));
        }
        for p in self.seen.iter().flatten() {
            if self.wheel.is_some() && wheel_keys::action_slot(p.action_hash())
                .is_some_and(|i| self.wheel_offers[usize::from(i)]) { continue; }
            if self.reviewed.is_some() && reviewed_keys::action_slot(p.action_hash())
                .is_some_and(|i| self.reviewed_offers[usize::from(i)]) { continue; }
            if p.label().is_empty() && self.hud.iter().flatten().any(|a| a.id == p.action_hash()) { continue; }
            if slot_for(p.action_hash()).is_some_and(|i| self.offers & (1 << i) != 0)
                || (self.offers & 8 != 0 && p.action_hash() == 0 && matches!(p.label(), "Close" | "\u{5173}\u{95ed}")) { continue; }
            let text = workbench_prompt_label(p.label(), p.description().unwrap_or("Unknown Action"));
            out.push(Row::new(shorten(&text, 18), Style::Item, Target::Detail(Entry::Seen(*p))).right("Details"));
        }
        out
    }
    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![
            Row::new("Keybinding Workbench", Style::Title, Target::None).right("Native Keyboard and Mouse"),
            Row::new("Current State", Style::Tabs, Target::Live).right("All States"),
        ];
        if let Some(entry) = self.nav.detail { self.detail(&mut rows, entry); }
        else {
            let (items, count) = match self.nav.page {
                Page::Live => {
                    let (seat, category) = seat_info(self.seat);
                    let (seat, category) = if let Some(name) = layer_label(self.layer) { (name, "Menus, HUD, Wheels and Replay") }
                        else if self.workout > 0 { (match self.workout { 3 => "Workout / Equipment", 2 => "Workout / Equipment Prompts", _ => "Minigames / Workout Candidates" }, "Minigames / Sports and Leisure") }
                        else { (seat, category) };
                    let shortcut = categories().iter().position(|c| c.name == category).map(|id| Target::Category(id as u16)).unwrap_or_default();
                    rows.push(Row::new(seat, Style::Tag, shortcut).right(if shortcut != Target::None { "Bindings for This State" } else { "Live Context" }));
                    let items = self.current_entries();
                    let count = items.len();
                    (items.into_iter().skip(self.nav.offset).take(context_ui::LIST_ROWS).collect(), count)
                }
                Page::Categories => {
                    let groups = categories();
                    let total = hot::catalog().map_or(0, |c| c.len());
                    rows.push(Row::new("All States / By Category", Style::Tag, Target::None).right(format!("{total} references")));
                    (groups.iter().enumerate().skip(self.nav.offset).take(context_ui::LIST_ROWS).map(|(id, group)| {
                        Row::new(group.name, Style::Item, Target::Category(id as u16)).right(format!("{} entries", group.actions.len()))
                    }).collect(), groups.len())
                }
                Page::Category(id) => {
                    let group = categories().get(id as usize);
                    rows.push(Row::new(group.map_or("Category not found", |g| g.name), Style::Tag, Target::Back).right("Back to Categories"));
                    let actions = group.map_or(&[][..], |g| g.actions.as_slice());
                    (actions.iter().skip(self.nav.offset).take(context_ui::LIST_ROWS).filter_map(|&hash| {
                        let item = hot::action_info(hash)?;
                        Some(Row::new(shorten(&item.name, 18), Style::Item, Target::Detail(Entry::Catalog(hash))).right("Details"))
                    }).collect(), actions.len())
                }
            };
            let items: Vec<Row> = items;
            if items.is_empty() {
                rows.push(Row::new(if count > 0 { "No current actions on this page" } else if self.nav.page == Page::Live { "No interaction detected" } else { "Action catalog unavailable" }, Style::Quiet, Target::None));
            }
            rows.extend(items);
            while rows.len() < 9 { rows.push(Row::new("", Style::Quiet, Target::None)); }
            if count > context_ui::LIST_ROWS || self.nav.offset > 0 {
                rows.push(Row::new(if self.nav.offset > 0 { "Previous Page" } else { "" }, Style::Item,
                    if self.nav.offset > 0 { Target::Prev } else { Target::None })
                    .right(if self.nav.offset + context_ui::LIST_ROWS < count { "Next Page" } else { "" }));
            } else { rows.push(Row::new("Select an action to view its key or remap it", Style::Quiet, Target::None)); }
        }
        rows.push(Row::new("Close Panel", Style::Item, Target::Close).right("Esc / Mouse Side Button"));
        let footer = if self.wheel_save == wheel_keys::SaveStatus::Failed {
            format!("Wheel binding: {}", self.wheel_save_hint())
        } else { "↑ ↓ Select   ← → Change Page   Enter Confirm   Backspace Back".to_owned() };
        rows.push(Row::new(footer, Style::Footer, Target::None));
        let mut index = self.nav.row;
        if rows.get(index).is_none_or(|r| r.target == Target::None) {
            index = rows.iter().enumerate().skip(3).find(|(_, r)| r.target != Target::None).map_or(1, |(i, _)| i);
        }
        if let Some(row) = rows.get_mut(index) { row.selected = true; }
        rows
    }
}

impl ContextPanel {
    pub(super) fn draw(&mut self, host: &Host, list: &HostList, back: &ID3D12Resource, (width, height): (u32, u32), format: DXGI_FORMAT) {
        let state = hot::snapshot();
        if state & PANEL_OPEN == 0 { return; }
        if !focused() { hot::clear(); return; }
        let scale = (height / 1080).clamp(1, 3);
        let extent = (W * scale, H * scale);
        if width < extent.0 + 20 || height < extent.1 + 20 { hot::set_layout(None); return; }
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            // Old resources can still be recorded in a copy list waiting for its fence.
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new_size(host, format, scale, extent);
            self.rows.clear();
        }
        let Some(buffer) = &mut self.buffers else { hot::set_layout(None); return };
        let [interact, vehicle] = native_keys::SOURCES.map(|source| native_keys::resolve(source, true).unwrap_or(0));
        let view = View { nav: context_ui::nav(), state, offers: hot::offer_bits(state),
            keys: [interact, vehicle, vehicle, native_keys::world_key().unwrap_or(0), native_keys::examine_key()],
            road: drive_keys::current(), reviewed: reviewed_keys::enabled().then(|| std::array::from_fn(|i| reviewed_keys::key(i, true))),
            reviewed_offers: std::array::from_fn(|i| reviewed_keys::offered(i as u8)),
            wheel: wheel_keys::enabled().then(wheel_keys::current), wheel_offers: std::array::from_fn(|i| wheel_keys::offered(i as u8)),
            wheel_pending: wheel_keys::pending(), wheel_save: wheel_keys::save_status(),
            pending: native_keys::pending() || drive_keys::pending() || reviewed_keys::pending() || wheel_keys::pending(), seen: hot::observed_prompts(), seat: context_ui::seat(), layer: context_ui::layer(), workout: hot::workout_state(), hud: script_hud::snapshot() };
        let rows = view.rows();
        if rows != self.rows {
            let rgba = matches!(format, DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB);
            let sdr = rgba || matches!(format, DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB);
            let pixels = if sdr {
                workbench_art::paint(&rows, extent, scale, buffer.pitch as usize, rgba, view.nav.page == Page::Live)
            } else {
                let text: Vec<_> = rows.iter().map(|r| format!("{}  {}  {}", r.text, r.right, r.caps.join(" / "))).collect();
                colours(format).and_then(|c| workbench_text::paint_picker(&text, extent, PANEL_RIM * scale, scale, c, buffer.pitch as usize, false))
            };
            let Some(pixels) = pixels else { hot::set_layout(None); return };
            buffer.turn = (buffer.turn + 1) % UPLOADS;
            // SAFETY: the mapped upload is owned by this presenter and matches the picture footprint.
            unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), buffer.uploads[buffer.turn].1, pixels.len()); }
            buffer.fresh = true;
            self.rows = rows;
        }
        let origin = (width - extent.0 - 16, 16);
        let actual = (extent.0, (self.rows.len() as u32 * LINE_H + 2 * PANEL_RIM) * scale);
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        buffer.copy_to(list, back, origin, actual);
        let mut targets = [Target::None; PANEL_ROWS];
        for (i, row) in self.rows.iter().enumerate() { targets[i] = row.target; }
        let pages = view.nav.detail.is_none() && self.rows.get(9).is_some_and(|r| r.right == "Next Page");
        hot::set_layout(Some(PanelLayout { output: (width, height), origin, width: extent.0, scale, targets,
            split: Some((1, Target::Library)), page_next: pages.then_some(9) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_prompt_hides_engine_tags_and_uses_readable_fallbacks() {
        assert_eq!(workbench_prompt_label("~BLIP_PICKER_MULTI~ Fridge", "Context Interaction"), "Fridge");
        assert_eq!(workbench_prompt_label("~BLIP_PICKER_MULTI~ \u{51b0}\u{7bb1}", "Context Interaction"), "Fridge");
        assert_eq!(workbench_prompt_label("~BLIP_PICKER_MULTI~", "Context Interaction"), "Context Interaction");
        assert_eq!(workbench_prompt_label("~BLIP_PICKER_MULTI", "Context Interaction"), "Context Interaction");
        assert_eq!(workbench_prompt_label("UNKNOWN_INTERNAL_LABEL", "Context Interaction"), "Context Interaction");
        assert_eq!(workbench_prompt_label("Put down", "Context Interaction"), "Put Down");
        assert_eq!(workbench_prompt_label("Close", "Context Interaction"), "Close");
        assert_eq!(workbench_prompt_label("~INPUT_CONTEXT~Press E to Open", "Context Interaction"), "Press E to Open");
    }
    #[test]
    fn world_interaction_list_and_details_share_the_display_name() {
        let mut v = view();
        v.seen[0] = Some(hot::SeenPrompt::new("~BLIP_PICKER_MULTI~", 0xf2bb78bb));
        assert_eq!(v.live_label(3), "Context Interaction");
        v.seen[0] = Some(hot::SeenPrompt::new("~BLIP_PICKER_MULTI~ Fridge", 0xf2bb78bb));
        assert_eq!(v.live_label(3), "Fridge");
        v.seen[0] = Some(hot::SeenPrompt::new("Drink", 0));
        assert!(v.current_entries().iter().any(|row| row.text == "Drink"));
    }
    fn view() -> View {
        View { nav: context_ui::nav(), state: PANEL_OPEN | 18, offers: 18,
            keys: [b'F',b'F',b'F',0,b'I'], road: drive_keys::DEFAULTS, reviewed: None, reviewed_offers: [false; 2], wheel: None, wheel_offers: [false; 2],
            wheel_pending: false, wheel_save: wheel_keys::SaveStatus::Unchanged,
            pending: false, seen: [None; 4], seat: Seat::Driver, layer: Layer::Play, workout: 0, hud: [None;8] }
    }
    #[test]
    fn current_driving_preserves_multiple_offers_and_detail_has_separate_edit() {
        let mut v = view();
        let rows = v.rows();
        assert_eq!(rows[2].text, "Driving");
        assert_eq!(rows[3].target, Target::Detail(Entry::Live(1)));
        assert_eq!(rows[4].target, Target::Detail(Entry::Live(4)));
        assert_eq!(rows[5].target, Target::Detail(Entry::Drive(0)));
        v.nav.detail = Some(Entry::Drive(0));
        assert_eq!(v.rows()[5].caps, vec!["W"]);
        assert_eq!(v.rows()[6].target, Target::DriveEdit(0));
        v.nav.detail = Some(Entry::Live(4));
        let rows = v.rows();
        assert_eq!(rows[5].caps, vec!["I"]);
        assert_eq!(rows[6].target, Target::Edit(4));
        v.offers = 0;
        assert_eq!(v.rows()[6].target, Target::None);
    }

    #[test]
    fn wheel_entries_show_live_keys_and_only_edit_an_observed_wheel_action() {
        let mut v = view();
        v.layer = Layer::Wheel;
        v.wheel = Some([b'J', b'V']);
        v.wheel_offers = [true, false];
        let hash = wheel_keys::ACTIONS[0];
        let entries = v.current_entries();
        let row = entries.iter().find(|r| r.target == Target::Detail(Entry::Catalog(hash))).unwrap();
        assert_eq!(row.caps, vec!["J"]);
        assert!(!entries.iter().any(|r| r.target == Target::Detail(Entry::Catalog(wheel_keys::ACTIONS[1]))));
        v.nav.detail = Some(Entry::Hud(script_hud::Prompt {id: hash, route: script_hud::Route::Text, glyphs: [109,0,0,0,0,0]}));
        assert_eq!(v.rows()[5].caps, vec!["J"]);
        assert_eq!(v.rows()[6].target, Target::WheelEdit(0));
        v.wheel_offers[0] = false;
        assert_eq!(v.rows()[6].target, Target::None);
        v.wheel_offers[0] = true;
        v.layer = Layer::Play;
        assert_eq!(v.rows()[6].target, Target::None);
    }

    #[test]
    fn wheel_save_hints_distinguish_release_from_persistence() {
        use wheel_keys::SaveStatus;
        let mut v = view();
        for (status, pending, hint) in [
            (SaveStatus::Unchanged, false, ""),
            (SaveStatus::Saving, true, "Release the key to apply it. Saving..."),
            (SaveStatus::Saved, true, "Saved. Release the key to apply it."),
            (SaveStatus::Failed, true, "Release the key to apply it for this session"),
            (SaveStatus::Saving, false, "Applied for this session. Saving..."),
            (SaveStatus::Saved, false, "New key applied and saved"),
            (SaveStatus::Failed, false, "Applied for this session only"),
        ] {
            v.wheel_save = status;
            v.wheel_pending = pending;
            // another binding's pending release cannot change wheel feedback.
            v.pending = !pending;
            assert_eq!(v.wheel_save_hint(), hint);
        }
    }

    #[test]
    fn wheel_save_failure_survives_navigation_and_clears_after_success() {
        use wheel_keys::SaveStatus;
        let mut v = view();
        v.wheel = Some(wheel_keys::DEFAULTS);
        v.wheel_save = SaveStatus::Failed;
        v.nav.detail = Some(Entry::Catalog(wheel_keys::ACTIONS[0]));
        let rows = v.rows();
        assert_eq!(rows[7].text, "Applied for this session only");
        assert_eq!(rows.last().unwrap().text, "Wheel binding: applied for this session only");
        v.nav.detail = None;
        v.nav.page = Page::Categories;
        let rows = v.rows();
        assert!(rows.len() <= PANEL_ROWS);
        assert_eq!(rows.last().unwrap().text, "Wheel binding: applied for this session only");
        v.wheel_pending = true;
        assert_eq!(v.rows().last().unwrap().text, "Wheel binding: release the key to apply it for this session");
        v.wheel_pending = false;
        v.wheel_save = SaveStatus::Saved;
        assert_eq!(v.rows().last().unwrap().text, "↑ ↓ Select   ← → Change Page   Enter Confirm   Backspace Back");
        v.nav.detail = Some(Entry::Catalog(wheel_keys::ACTIONS[0]));
        assert_eq!(v.rows()[7].text, "New key applied and saved");
    }

    #[test]
    fn reviewed_trunk_entries_use_current_keys_but_require_an_offer_to_edit() {
        let mut v = view();
        let hash = reviewed_keys::ACTIONS[0];
        v.layer = Layer::Trunk;
        v.reviewed = Some([b'J', b'P']);
        v.reviewed_offers = [true, false];
        let entry = Entry::Catalog(hash);
        let entries = v.current_entries();
        assert!(entries.iter().any(|row| row.target == Target::Detail(entry)));
        assert!(!entries.iter().any(|row| row.target == Target::Detail(Entry::Catalog(reviewed_keys::ACTIONS[1]))));
        v.nav.detail = Some(entry);
        assert_eq!(v.rows()[6].target, Target::ReviewedEdit(0));
        v.reviewed_offers[0] = false;
        assert_eq!(v.rows()[6].target, Target::None);
    }
    #[test]
    fn menus_do_not_reuse_world_actions_and_workout_has_reference_rows() {
        let mut v = view();
        v.layer = Layer::Phone;
        assert_eq!(v.rows()[2].text, "Phone");
        assert_eq!(v.rows()[3].caps, vec!["Space"]);
        assert!(!v.current_entries().iter().any(|r| matches!(r.target, Target::Detail(Entry::Drive(_) | Entry::Live(_)))));
        v.layer = Layer::Play;
        v.workout = 1;
        assert_eq!(v.rows()[2].text, "Minigames / Workout Candidates");
        assert_eq!(v.rows()[3].caps, vec!["J", "K"]);
    }
    #[test]
    fn instrument_prompt_keeps_hud_keycaps_without_claiming_a_bind() {
        let mut v = view();
        let prompt = script_hud::Prompt {id: 33, route: script_hud::Route::Meter, glyphs: [90,91,0,0,0,0]};
        v.hud[0] = Some(prompt);
        assert!(v.current_entries().iter().any(|r| r.target == Target::Detail(Entry::Hud(prompt))));
        v.nav.detail = Some(Entry::Hud(prompt));
        assert_eq!(v.rows()[5].caps, vec!["Mouse1", "Mouse2"]);
        assert_eq!(v.rows()[6].target, Target::None);
    }
    #[test]
    fn native_workout_context_names_the_state_without_inventing_a_get_up_key() {
        let mut v = view();
        v.seat = Seat::Foot;
        v.offers = 0;
        v.workout = 3;
        let rows = v.rows();
        assert_eq!(rows[2].text, "Workout / Equipment");
        let exit = rows.iter().find(|r| r.target == Target::Detail(Entry::Catalog(0xe9094ba0))).unwrap();
        assert!(exit.caps.is_empty());
        assert_eq!(exit.text, "Stand Up / Exit (Script Mapping)");
        assert_eq!(exit.right, "Configuration Reference");
        v.layer = Layer::Phone;
        assert_eq!(v.rows()[2].text, "Phone");
    }
    #[test]
    fn every_view_fits_the_surface_and_the_themed_bitmap_is_not_blank() {
        let rows = view().rows();
        assert!(rows.len() <= PANEL_ROWS);
        let pitch = (W as usize * 4).next_multiple_of(256);
        let pixels = workbench_art::paint(&rows, (W,H), 1, pitch, true, true).unwrap();
        assert_eq!(pixels.len(), pitch * H as usize);
        assert!(pixels.chunks_exact(4).any(|p| p[1] > 180));
        if let Some(path) = std::env::var_os("DARNER_TEST_WORKBENCH_CAPTURE") {
            // The test fixture contains only handwritten labels and synthetic seat/offer bits.
            std::fs::write(path, pixels).unwrap();
        }
    }
}
