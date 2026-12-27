# Windows x64, MSVC toolchain and Windows SDK
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$originalFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    # Keep compiler diagnostics in the binary independent of the builder's profile.
    $flags = @()
    if ($originalFlags) { $flags += $originalFlags }
    elseif ($env:RUSTFLAGS) { $flags += ($env:RUSTFLAGS -split '\s+') }
    $flags += "--remap-path-prefix=$env:USERPROFILE=/rust-home"
    $flags += "--remap-path-prefix=$PSScriptRoot=/pulse"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    function Invoke-PulseCargo {
        & cargo.exe @args
        if ($LASTEXITCODE -ne 0) { throw "cargo $args failed ($LASTEXITCODE)" }
    }
    Invoke-PulseCargo fmt --all '--' --check
    Invoke-PulseCargo clippy --locked --all-targets --all-features --release '--' -D warnings
    Invoke-PulseCargo test --locked --release
    Invoke-PulseCargo build --locked --release

    $exe = Join-Path $PSScriptRoot 'target\release\Pulse.exe'
    $test = Start-Process -FilePath $exe -ArgumentList '--self-test' -WindowStyle Hidden -PassThru
    if (-not $test.WaitForExit(60000)) { throw 'Read-only self-test timed out.' }
    if ($test.ExitCode -ne 0) { throw "Read-only self-test failed ($($test.ExitCode))" }

    New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
    Copy-Item -LiteralPath $exe -Destination 'dist\Pulse.exe' -Force
    $sha = (Get-FileHash -LiteralPath 'dist\Pulse.exe' -Algorithm SHA256).Hash.ToLowerInvariant()
    "$sha  Pulse.exe" | Set-Content -LiteralPath 'dist\SHA256SUMS.txt' -Encoding ascii
    Write-Output "Pulse.exe verified. SHA-256 $sha"
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags
    Pop-Location
}
