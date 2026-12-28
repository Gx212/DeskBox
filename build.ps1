$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Push-Location $root
try {
    # 1. Dynamically locate rust-lld from the active rustc sysroot.
    $sysroot = (& rustc --print sysroot).Trim()
    $lld = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe'
    if (-not (Test-Path $lld)) {
        throw "rust-lld.exe not found at: $lld"
    }

    # 2. Dynamically locate windows_x86_64_msvc import library inside CARGO_HOME.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $regSrc = Join-Path $cargoHome 'registry\src'
    $winLib = $null
    if (Test-Path $regSrc) {
        $winLib = Get-ChildItem -Path $regSrc -Recurse -Filter 'windows.0.52.0.lib' -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty DirectoryName
    }
    if (-not $winLib) {
        throw "windows.0.52.0.lib not found under $regSrc (expected crate windows_x86_64_msvc-0.52.6)."
    }

    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = $lld
    $env:RUSTFLAGS = @(
        '-C', 'linker-flavor=lld-link',
        '-C', 'link-arg=/NODEFAULTLIB',
        '-C', 'link-arg=/ENTRY:mainCRTStartup',
        '-C', 'link-arg=/SUBSYSTEM:WINDOWS',
        '-C', 'link-arg=/OPT:REF,ICF',
        '-C', 'link-arg=/MERGE:.rdata=.text',
        '-L', "native=$winLib"
    ) -join ' '

    Write-Host "Building DeskBox (release, no_std + Analytical SDF + Win11 Acrylic)..." -ForegroundColor Cyan
    cargo build --release --offline
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    Copy-Item -Force (Join-Path $root 'target\x86_64-pc-windows-msvc\release\DeskBox.exe') (Join-Path $dist 'DeskBox.exe')
    Copy-Item -Force (Join-Path $root '恢复原桌面.cmd') (Join-Path $dist '恢复原桌面.cmd')
    $sizeKb = [Math]::Round((Get-Item (Join-Path $dist 'DeskBox.exe')).Length / 1KB, 1)
    Write-Host "Build succeeded: $dist\DeskBox.exe ($sizeKb KB)" -ForegroundColor Green
} finally {
    Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER -ErrorAction SilentlyContinue
    Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
    Pop-Location
}
