# Host integration

## Rust hosts

Add `native-key-sdk` to your Cargo dependencies. Construct one `native_key_sdk::NativeKey` per host session. Pass nondecreasing `u64` timestamps in milliseconds from the same monotonic clock. Refresh live actions with `observe`. Offers expire after 420 ms, except `World`, which expires after 750 ms. Use its snapshot to render the workbench and use your own input backend to apply and save captured keys. Run the example and tests in this repository before wiring the API into your host.

On Windows x64, `tools/build.ps1 -Mode plugin` builds `build/native_key_sdk.dll`. The plugin shares the existing versioned event protocol and keeps the original export for compatibility. The Rust API can be used directly without loading a plugin.

## Existing Windows x64 integrations

The files under `native-kbm/` use their target hosts' private crate APIs. Use the source overlay that matches your checkout. For a new host, implement its own input, rendering, loading, and resource adapters around the Rust library.

### Checked source overlay

The Darner integration tool verifies the baseline sources and patch checksums, then plans the changes. `--apply` writes them and backs up existing files under `.native-kbm-backups/` in the external checkout. Reapplying the same source revision is idempotent. It also updates an exact match of the previous shipped overlay. Local edits require a manual merge.

```powershell
$HostSource = 'C:\src\Darner'
python tools/integrate_darner.py $HostSource
python tools/integrate_darner.py $HostSource --apply
.\tools\build.ps1 -WorkspaceRoot $HostSource -Package darner -Mode check
.\tools\build.ps1 -WorkspaceRoot $HostSource -Package darner -Mode build
```

Place `native-kbm/` next to `darner.exe`, with `phone-ui/native-kbm.blake3` inside it. Run `.\tools\build.ps1 -Mode plugin` in the SDK checkout, then copy `build/native_key_sdk.dll` to `native-kbm/plugins/darner-context-hotkey.dll` next to the runtime. Direct startup discovers the package when both files are present. Set `game_dir` and `data_dir` in the host configuration.

### Manual source overlay

Copy the corresponding VIctory files into a compatible external workspace.

| Source | Destination in that workspace |
| --- | --- |
| `native-kbm/victory-core/*` | `crates/victory-core/src/` |
| `native-kbm/victory-loader/scarlett_mouse.rs` | `crates/victory-loader/src/scarlett_mouse.rs` |
| `native-kbm/victory-game/prompts/native.rs` | `crates/victory-game/src/prompts/native.rs` |
| `native-kbm/victory-gpu/host/*` | `crates/victory-gpu/src/host/` |
| `native-kbm/victory-app/run.rs` | `apps/victory/src/run.rs` |

Build the integrated host with `.\tools\build.ps1 -WorkspaceRoot $HostSource -Package victory -Mode build`. Run `.\tools\build.ps1 -Mode plugin` in the SDK checkout to produce `build/native_key_sdk.dll`. Copy it as `victory-context-hotkey.dll` to the `plugins/` directory one level above the directory containing `victory.exe`.

Set `game_dir` through `victory.toml` or `VICTORY_GAME_DIR`. For a manual launch, set `VICTORY_PC_CONTROLS`, `VICTORY_NATIVE_HOT_KEYS`, and `VICTORY_NATIVE_CONTEXT_PLUGIN` to `1`.

## Local package and verification

Place your local native input package in the directory expected by the host. `phone-ui/` contains the generated `data-native-*.rpf`, keycap atlas, prompt binding index, and `native-kbm.blake3` manifest. `plugins/` contains the context hotkey plugin and optional `context-actions.tsv` and `script-hud.tsv` tables. Install the runtime dependencies required by your host and renderer.

Game-supplied text and names from local catalog files retain their supplied language. Provide English display names in local catalogs for an English workbench.

Verify the standalone library with `cargo test --locked` and the checked source installer with `python -m unittest discover -s tools -p test_integrate_darner.py`. In the checked external workspace, run the targeted tests below.

```sh
cargo test --locked -p darner-game --lib prompts::native::tests -- --test-threads=1
cargo test --locked -p darner-hle --lib modules::lifecycle:: -- --test-threads=1
cargo test --locked -p darner-hle --lib modules::gameinput::native_devices:: -- --test-threads=1
cargo test --locked -p darner-gpu --lib host::context_panel::tests -- --test-threads=1
```

Verify gameplay actions and remapping in the running game using the matching local package.
