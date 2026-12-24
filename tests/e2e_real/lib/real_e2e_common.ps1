$ErrorActionPreference = "Stop"

$script:E2ERepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
. (Join-Path $script:E2ERepoRoot "scripts\lib\astral_http_auth.ps1")

function Get-E2ERepoRoot {
    return $script:E2ERepoRoot
}

function Initialize-E2E {
    $repoRoot = Get-E2ERepoRoot
    Import-AstralDotEnv -RepoRoot $repoRoot
    return $repoRoot
}

function Wait-E2EReady {
    param(
        [Parameter(Mandatory = $true)][string]$BaseUrl,
        [string]$ServiceName = "service",
        [int]$TimeoutSec = 90
    )
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        try {
            $ready = Invoke-RestMethod -Uri "$BaseUrl/health/ready" -Method Get -TimeoutSec 5
            if ($ready.status -eq "ready") {
                Write-Host "OK $ServiceName ready ($BaseUrl)" -ForegroundColor Green
                return
            }
        } catch { }
        Start-Sleep -Seconds 2
    }
    throw "$ServiceName not ready at $BaseUrl"
}

function Get-E2EJsonFile {
    param([Parameter(Mandatory = $true)][string]$Path)
    return Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json
}
