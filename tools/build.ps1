param(
    [ValidateSet('check','build','test','plugin')][string]$Mode = 'build',
    [string]$WorkspaceRoot,
    [string]$Package,
    [string]$OutputRoot,
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
$addonRoot = Split-Path -Parent $PSScriptRoot
if (!(Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Install Rust and add Cargo to PATH.'
}
$cargoArgs = @('--locked')
if ($Offline) { $cargoArgs += '--offline' }

if ($Mode -eq 'plugin') {
    if ($WorkspaceRoot -or $Package) { throw 'Plugin mode builds the SDK in this checkout.' }
    if (!$OutputRoot) { $OutputRoot = Join-Path $addonRoot 'build' }
    $output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
    $targetDir = Join-Path $addonRoot 'target'
    $target = 'x86_64-pc-windows-msvc'
    Push-Location -LiteralPath $addonRoot
    try {
        & cargo test @cargoArgs --target-dir $targetDir --target $target
        if ($LASTEXITCODE -ne 0) { throw 'SDK tests failed.' }
        & cargo build @cargoArgs --release --lib --target-dir $targetDir --target $target
        if ($LASTEXITCODE -ne 0) { throw 'Plugin build failed.' }
        [System.IO.Directory]::CreateDirectory($output) | Out-Null
        $dll = 'native_key_sdk.dll'
        $artifact = Join-Path $targetDir "$target/release/$dll"
        $destination = Join-Path $output $dll
        Copy-Item -LiteralPath $artifact -Destination $destination -Force
        Write-Output $destination
    } finally {
        Pop-Location
    }
    return
}

if ($OutputRoot) { throw 'OutputRoot is only used in plugin mode.' }
$sourceRoot = if ($WorkspaceRoot) { (Resolve-Path -LiteralPath $WorkspaceRoot).Path } else { $addonRoot }
if (!(Test-Path -LiteralPath (Join-Path $sourceRoot 'Cargo.toml') -PathType Leaf)) {
    throw 'The source workspace must contain Cargo.toml.'
}
if ($Package) { $cargoArgs += @('--package', $Package) }
if ($Mode -eq 'build') { $cargoArgs += '--release' }
if ($Mode -eq 'test' -and $WorkspaceRoot -and !$Package) { $cargoArgs += '--workspace' }
Push-Location -LiteralPath $sourceRoot
try {
    & cargo $Mode @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo $Mode failed." }
} finally {
    Pop-Location
}
