# Cài và điều khiển Cascade trên Windows. Cần Docker Desktop.
param([string]$Command, [string]$Cli)
$ErrorActionPreference = "Stop"
$file = Join-Path $PSScriptRoot "compose.yml"
$port = if ($env:CASCADE_PORT) { $env:CASCADE_PORT } else { "8098" }
function dc { docker compose -f $file @args }
function up { dc up -d; if ($LASTEXITCODE -eq 0) { Write-Host "Mo http://localhost:$port" } }
function fetch { dc pull; if ($LASTEXITCODE -ne 0) { dc build } }
function usage { Write-Host "Dung: cascade.ps1 install|start|stop|update|status|logs|login <agy|claude|codex>"; exit 1 }

switch ($Command) {
  "install" { if (-not (Get-Command docker -ErrorAction SilentlyContinue)) { Write-Host "Hay cai Docker Desktop truoc."; exit 1 }; fetch; up }
  "start" { up }
  "stop" { dc down }
  "update" { git -C (Split-Path $PSScriptRoot) pull --ff-only; fetch; up }
  "logs" { dc logs -f --tail 100 }
  "status" { dc ps; dc exec cascade sh -c "agy login --status; claude auth status; codex login status" }
  "login" {
    switch ($Cli) {
      "agy" { dc exec cascade agy login --no-browser }
      "claude" { dc exec cascade claude auth login }
      "codex" { dc exec cascade codex login --device-auth }
      default { usage }
    }
  }
  default { usage }
}
