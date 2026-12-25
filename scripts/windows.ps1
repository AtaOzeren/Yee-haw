# The Makefile's jobs for Windows, where make is usually missing:
#
#   powershell -ExecutionPolicy Bypass -File scripts\windows.ps1 check
#
#   check  lint and run every test
#   dev    run the app with live reload
#   dist   build the app and its installer

param(
    [Parameter(Mandatory)]
    [ValidateSet('check', 'dev', 'dist')]
    [string]$Job
)

$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
$App = Join-Path $Root 'app'
$Target = 'x86_64-pc-windows-msvc'
$Sidecars = Join-Path $App 'src-tauri\binaries'

# Windows PowerShell does not stop when a program fails, so every program runs through this.
function Invoke-Program {
    param([string]$Program, [string[]]$Arguments)
    Write-Host "> $Program $($Arguments -join ' ')" -ForegroundColor DarkGray
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program failed with exit code $LASTEXITCODE."
    }
}

function Install-AppPackages {
    if (-not (Test-Path (Join-Path $App 'node_modules'))) {
        Invoke-Program 'npm.cmd' @('--prefix', $App, 'ci')
    }
}

# The window's web files, which the app embeds.
function Build-Ui {
    Install-AppPackages
    Invoke-Program 'npm.cmd' @('--prefix', $App, 'run', 'build')
}

function Invoke-Check {
    Build-Ui
    Invoke-Program 'cargo' @('fmt', '--all', '--check')
    Invoke-Program 'cargo' @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings')
    Invoke-Program 'npm.cmd' @('--prefix', $App, 'run', 'check')
    Invoke-Program 'cargo' @('test', '--workspace')
    Invoke-Program 'npm.cmd' @('--prefix', $App, 'test')
}

function Start-Dev {
    Install-AppPackages
    Push-Location $App
    try { Invoke-Program 'npx.cmd' @('tauri', 'dev') } finally { Pop-Location }
}

# The app carries the CLI next to its own program, as on macOS.
function Build-Installer {
    Install-AppPackages
    Invoke-Program 'cargo' @('build', '-p', 'yeehaw-cli', '--release', '--target', $Target)
    New-Item -ItemType Directory -Force $Sidecars | Out-Null
    Copy-Item (Join-Path $Root "target\$Target\release\yeehaw.exe") (Join-Path $Sidecars "yeehaw-$Target.exe")
    Push-Location $App
    try {
        Invoke-Program 'npx.cmd' @(
            'tauri', 'build', '--target', $Target, '--bundles', 'nsis',
            '--config', 'src-tauri/tauri.release.conf.json'
        )
    } finally { Pop-Location }
    Get-ChildItem (Join-Path $Root "target\$Target\release\bundle\nsis\*.exe")
}

Push-Location $Root
try {
    switch ($Job) {
        'check' { Invoke-Check }
        'dev' { Start-Dev }
        'dist' { Build-Installer }
    }
} finally { Pop-Location }
