# GTA 6 NativeKey SDK

NativeKey SDK is a Rust library for context-sensitive key remapping in GTA 6 projects. It tracks available actions, routes the next key press to a selected action, and reports the edit state to the host. The repository also includes Windows integration source for native keyboard and mouse input, in-game prompts, and a keybinding workbench.

[Compatibility](#rust-project-compatibility) · [Rust quick start](#use-from-rust) · [Windows plugin](#build-the-windows-plugin) · [In-game setup](#prepare-local-game-resources) · [Development](#development)

## Features

- **Context-aware remapping.** Track which interaction, vehicle, world, and inspect actions the host currently offers. The picker captures a key after the user selects an available action.
- **In-game workbench.** The Windows integration source includes current-context and action-catalog views, editable bindings, and confirmation and conflict feedback.
- **Keyboard and mouse prompts.** The integration can use a local keycap atlas and prompt binding index to display keys for supported actions.
- **Two integration entry points.** Use the typed Rust API or build a Windows x64 DLL with a versioned event protocol.

## Rust project compatibility

Any GTA 6 project written in Rust can integrate the NativeKey SDK core through Cargo on a target with the Rust standard library. The core requires Rust 1.85 or newer, uses the standard library as its sole dependency, and works independently of the launcher or runtime.

| Component | Requirements |
| --- | --- |
| Rust core | Rust 1.85 or newer and the standard library |
| Windows plugin | Windows x64, Rust MSVC, and Visual Studio C++ Build Tools |
| In-game input, keycaps, and workbench | A compatible Windows x64 host, an adapter for its input, action, and rendering APIs, and local resources for the target game build |
| Local resource and verification tools | Python 3.12 or newer, plus dependencies from [`requirements.txt`](requirements.txt) |

For existing Windows hosts, use the source overlay that matches the host checkout. For a new host, use the core and implement its input, rendering, and binding storage adapters. [Host integration guide](docs/host-integration.md)

## Use from Rust

Add this dependency to your project's `Cargo.toml`.

```toml
[dependencies]
native-key-sdk = { git = "https://github.com/tuantuanSama/GTA-6-NativeKey-SDK.git" }
```

For a local checkout, use `native-key-sdk = { path = "../GTA-6-NativeKey-SDK" }`.

Create one picker per host session. This example simulates an available inspect action and changes its key from E to F.

```rust
use native_key_sdk::{EditStatus, KeyOutcome, NativeKey, Offer};

fn main() {
    let mut picker = NativeKey::new();
    let mut inspect_key = u32::from(b'E');

    picker.observe(Offer::Examine, 0);
    picker.toggle_panel();
    assert!(picker.select_offer(Offer::Examine, 1));

    let key = u32::from(b'F');
    if let KeyOutcome::Capture(Offer::Examine) = picker.key_down(key, 2) {
        inspect_key = key;
        picker.report_result(EditStatus::APPLIED, 2);
    }

    assert_eq!(inspect_key, key);
    assert!(picker.snapshot(3).editing.is_none());
}
```

Pass nondecreasing `u64` timestamps in milliseconds from one monotonic clock. Refresh each live action with `observe` while it remains available. Ordinary offers expire after 420 ms and `World` offers expire after 750 ms. The host renders the picker from `snapshot`, validates and saves captured keys, and reports the outcome back to the SDK.

To try the full synthetic example, run the following from the SDK checkout. The example uses generated input events and runs without game files. [Example source](examples/standalone.rs)

```sh
cargo run --locked --example standalone
```

## Build the Windows plugin

From the SDK checkout, run PowerShell with Rust MSVC and Visual Studio C++ Build Tools available.

```powershell
.\tools\build.ps1 -Mode plugin
```

The script runs the SDK tests and writes `build/native_key_sdk.dll`. Pass `-OutputRoot` to select a different destination. For a new integration, use `native_key_context_hotkey_v5`. The DLL also exposes the original entry point used by existing host overlays. [Versioned event protocol](src/protocol.rs)

## Prepare local game resources

1. Use a compatible host checkout and follow its integration instructions. [Host integration guide](docs/host-integration.md)
2. Generate the resource package from your own `data.rpf`. Run the commands below from the SDK checkout. [Release patch](https://github.com/tuantuanSama/GTA-6-NativeKey-SDK/releases/tag/v0.1.0-native-kbm-patch)

   ```powershell
   python -m pip install -r requirements.txt
   python tools/patch_native_kbm_rpf.py apply --game-dir 'D:\Games\GTA6' --output 'D:\NativeKeyRuntime'
   ```

   The command writes `D:\NativeKeyRuntime\native-kbm`. You can supply an extracted patch bundle with `--bundle-dir`. If the tool rejects your `data.rpf`, check that the patch matches your exact game build.

3. Install the generated `native-kbm/` directory where your host expects it. Its `phone-ui/` directory carries the patched archive, keycap atlas, prompt binding index, and resource manifest. Its `plugins/` directory carries the host's plugin and action metadata where available.

### Use the in-game workbench

1. Open the workbench with the configured hotkey when an eligible interaction prompt is visible.
2. Use the up and down arrow keys to select an action and Enter to open its details. Choose **Remap**, then press the new key. The workbench shows whether the change was applied or whether the key conflicts with an existing binding.
3. Use Backspace to return to the previous view or Esc to cancel an active edit or close the workbench.

## Repository layout

```mermaid
flowchart LR
    Host["Host input and live actions"] --> SDK["NativeKey SDK"]
    SDK --> Panel["Host workbench and binding storage"]
    Tools["Local binding and keycap tools"] --> Panel
```

| Path | Contents |
| --- | --- |
| [`src/`](src/) | Typed Rust API and the versioned plugin entry point |
| [`examples/`](examples/) | Standalone example with synthetic input |
| [`tests/`](tests/) | Remapping state and plugin protocol tests |
| [`native-kbm/`](native-kbm/) | Windows host integration source overlays |
| [`bindings/`](bindings/) | Binding overrides, keycap tools, and binding verification tests |
| [`tools/`](tools/) | Build, staging, catalog, and package verification tools |
| [`bindings.ini`](bindings.ini) | Default keybinding template |

## Development

Run these commands from the SDK checkout.

```sh
cargo check --locked
cargo test --locked
cargo build --locked --release
```

In-game development focuses on on-foot movement and combat, interactions with items and the environment, and keeping prompts in sync with remapped keys. Live gameplay verification is ongoing for item drop and put-down, binding persistence, key release behavior, and equipment wheel actions. Report in-game issues with the game build, host revision, affected action, and steps to reproduce. [Issue tracker](https://github.com/tuantuanSama/GTA-6-NativeKey-SDK/issues)

## License and game resources

The source is licensed under the GNU General Public License v3. [License text](LICENSE)

Use your own game files to generate the local resources required by the in-game integrations. [Asset policy](docs/asset-policy.md)
