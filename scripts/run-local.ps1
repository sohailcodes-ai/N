#!/usr/bin/env powershell
# N Genesis - Local Windows Runtime Startup Script
# Starts the simulation, API, and dashboard locally

# Configuration
$workspace = "C:\Users\SOHAIL\Desktop\N"
$dashboardPort = 8080

Write-Host "=== N Genesis Local Runtime Startup ===" -ForegroundColor Cyan
Write-Host ""

# 1. Check prerequisites
Write-Host "1. Checking prerequisites..." -ForegroundColor Yellow

if (Get-Command dotnet.exe -ErrorAction SilentlyContinue) {
    $dotnetVersion = dotnet --version
    Write-Host "  .NET SDK $dotnetVersion found" -ForegroundColor Green
} else {
    Write-Warning "dotnet not found in PATH. Some features may be limited."
}

if (Get-Command cargo.exe -ErrorAction SilentlyContinue) {
    Write-Host "  cargo found" -ForegroundColor Green
} else {
    Write-Error "cargo not found! Rust is required."
    exit 1
}

Write-Host ""

# 2. Check disk space
Write-Host "2. Checking disk space..." -ForegroundColor Yellow

$disk = Get-PSDrive C
$freeGB = [math]::Floor($disk.Free / 1GB)
Write-Host "  Free disk space: ${freeGB} GB" -ForegroundColor Green

if ($freeGB -lt 5) {
    Write-Warning "Less than 5 GB free. Build may fail or run slowly."
} else {
    Write-Host "  Sufficient disk space available" -ForegroundColor Green
}

Write-Host ""

# 3. Build the simulation
Write-Host "3. Building simulation..." -ForegroundColor Yellow

Set-Location $workspace

# Build the simulation crate
$buildResult = cargo build -p n-simulation 2>&1
$buildExitCode = $LASTEXITCODE

if ($buildExitCode -ne 0) {
    Write-Error "Build failed!"
    Write-Error $buildResult
    exit 1
}
Write-Host "  Build successful" -ForegroundColor Green

Write-Host ""

# 4. Start the simulation runtime
Write-Host "4. Starting simulation runtime..." -ForegroundColor Yellow

Write-Host "  Starting simulation with cognition enabled and seed 42..." -ForegroundColor Green

$simProcess = & cargo run -p n-simulation -- --headless --cognition --seed 42 -v 2>&1

# Wait a moment for startup
Start-Sleep -Seconds 5

Write-Host "  Simulation process running..." -ForegroundColor Green

# 5. Start the API/dashboard
Write-Host ""

# The simulation binary should start the API on localhost:8080
$apiUrl = "http://localhost:$dashboardPort"

Write-Host "  Dashboard will be available at: $apiUrl" -ForegroundColor Green
Write-Host "  Press Ctrl+C to stop the simulation and shutdown..." -ForegroundColor Yellow

Write-Host ""

# 6. Display the dashboard URL
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "N Genesis Local Runtime"
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "Dashboard URL: $apiUrl"
Write-Host "Simulation running with cognition enabled"
Write-Host "Seed: 42 (deterministic replay)"
Write-Host "Press Ctrl+C to stop"
Write-Host "========================================" -ForegroundColor Cyan

Write-Host ""

# 7. Handle Ctrl+C
function Ctrl-Chandler {
    Write-Host ""
    Write-Host "Shutting down..." -ForegroundColor Yellow
    if ($simProcess) {
        try {
            $simProcess.CloseMainWindow() | Out-Null
            $simProcess.WaitForExit() | Out-Null
        } catch {
            # Process already terminated
        }
    }
    exit 0
}

Register-EngineEvent -SourceIdentifier "CtrlC" -Action { & Ctrl-Chandler } -SupportEvent

# Wait for Ctrl+C
Do {
    Start-Sleep -Seconds 1
} While (-not $CTRL_C_EVENT -or $simProcess -and (Get-Process $simProcess.Id -ErrorAction SilentlyContinue))

# Cleanup
Write-Host "Cleaning up..." -ForegroundColor Yellow
exit 0