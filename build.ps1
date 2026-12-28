$ErrorActionPreference = 'Stop'
$saved = $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS
Push-Location $PSScriptRoot
try {
    # No Visual C++ runtime to install, and no folder names from this computer in the plugin.
    $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = "-Ctarget-feature=+crt-static", "--remap-path-prefix=$cargo=cargo" -join [char]0x1f
    $short = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($cargo).ShortPath
    # CFLAGS cannot hold a path with spaces.
    if ($cargo -notmatch ' ') { $env:CFLAGS = "/d1trimfile:$cargo\ /d1trimfile:$short\" }
    cargo test --release --locked
    if ($LASTEXITCODE) { throw 'Plugin tests failed' }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Plugin build failed' }
    $out = Join-Path $PSScriptRoot 'target\bundled'

    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item -LiteralPath 'target\release\goa_gen.dll' -Destination (Join-Path $out 'Goa-Gen AI MIDI.vst3')
    Copy-Item -LiteralPath 'target\release\goa_gen.dll' -Destination (Join-Path $out 'Goa-Gen AI MIDI.clap')
    Get-ChildItem -LiteralPath $out
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS = $saved
    Pop-Location
}

