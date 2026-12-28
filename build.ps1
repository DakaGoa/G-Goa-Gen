$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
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
    Pop-Location
}

