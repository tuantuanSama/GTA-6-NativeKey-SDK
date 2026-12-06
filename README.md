# GTA 6 NativeKey SDK

NativeKey SDK provides a Rust state machine for context-sensitive keyboard and mouse controls. A host reports available actions, opens the keybinding workbench, selects an action, and applies the captured key. The repository also contains Windows x64 game integration sources and Python tools for preparing local keybinding resources.

## Rust project compatibility

Any GTA 6 project written in Rust can integrate the NativeKey SDK core through Cargo. The core requires Rust 1.85 or newer and the Rust standard library, has no third-party dependencies, and works independently of the launcher or runtime.

For in-game keyboard and mouse support, connect the SDK to your project's input, game actions, and workbench rendering. Use local resources that match the target game build. See the [host integration guide](docs/host-integration.md).

## Use from Rust

Add the following entry to your project's `Cargo.toml`.

```toml
[dependencies]
native-key-sdk = { git = "https://github.com/tuantuanSama/GTA-6-NativeKey-SDK.git" }
```

For a local checkout, use `native-key-sdk = { path = "../GTA-6-NativeKey-SDK" }`.

```sh
cargo check --locked
cargo test --locked
cargo build --locked --release
cargo run --locked --example standalone
```

The host supplies input events, live action offers, and monotonic timestamps in milliseconds. It also owns input capture, rendering, and saving remapped keys. The [sample host](examples/standalone.rs) uses synthetic events and runs without game files.

Build the Windows x64 plugin from a PowerShell session with Rust MSVC and Visual Studio C++ Build Tools available.

```powershell
.\tools\build.ps1 -Mode plugin
```

The plugin is written to `build/native_key_sdk.dll`. Plugin hosts can use `native_key_context_hotkey_v5` through the [versioned event protocol](src/protocol.rs). See the [integration guide](docs/host-integration.md) for platform and in-game integration requirements.

## Repository layout

```mermaid
flowchart LR
    Host["Rust host"] -->|"Action and input events"| SDK["NativeKey SDK"]
    SDK -->|"Available actions and capture state"| Host
    Tools["Local binding and keycap tools"] -->|"Keybinding resources"| Host
```

| Path | Purpose |
| --- | --- |
| `src/` | Rust library and versioned plugin entry point |
| `examples/` | Sample Rust host |
| `native-kbm/` | Optional Windows x64 host integration sources |
| `bindings/` | Binding overrides, keycap tools, and verification tests |
| `tools/` | Build, staging, catalog, and package verification tools |
| `bindings.ini` | Default keybinding template |

## Prepare local game resources

The Rust library and its tests use synthetic data. Running the in-game integration requires your own game files, a compatible host, and a matching local resource package. The patch tool can build the package against your own `data.rpf` using the matching [release patch](https://github.com/tuantuanSama/GTA-6-NativeKey-SDK/releases/tag/v0.1.0-native-kbm-patch). Use Python 3.12 or newer for the resource tools.

```powershell
python -m pip install -r requirements.txt
python tools/patch_native_kbm_rpf.py apply --game-dir 'D:\Games\GTA6' --output 'D:\NativeKeyRuntime'
```

Install the generated `native-kbm/` package at the location expected by your [host](docs/host-integration.md). When an interaction prompt is visible, press the configured hotkey to open the workbench. Use the arrow keys and Enter to select an action, then press its new key.

The in-game integration is in development. Current work covers on-foot movement and combat, item and environment interactions, context detection, and synchronization between prompts and remapped keys. Live testing is still needed for item drop and put-down, persistence, release behavior, and several equipment wheel actions.

See the [asset policy](docs/asset-policy.md) for local data handling. The source is licensed under the [GNU General Public License v3](LICENSE).
