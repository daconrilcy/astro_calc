<#
.SYNOPSIS
    Bootstrap du stack Docker Astral apres docker compose up.
#>
param(
    [string]$CalculatorUrl = "http://localhost:8080",
    [string]$LlmUrl = "http://localhost:8081",
    [string]$FromRevision = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "lib\astral_http_auth.ps1")
. (Join-Path $PSScriptRoot "lib\sync_llm_catalog.ps1")
. (Join-Path $PSScriptRoot "lib/calculation_migrations.ps1")
Import-AstralDotEnv -RepoRoot $repoRoot

function Wait-HttpOk {
    param(
        [string]$Url,
        [int]$Retries = 45,
        [int]$DelaySec = 2
    )
    for ($i = 1; $i -le $Retries; $i++) {
        try {
            $r = Invoke-WebRequest -Uri $Url -UseBasicParsing -TimeoutSec 5
            if ($r.StatusCode -ge 200 -and $r.StatusCode -lt 300) {
                return $true
            }
        } catch {
            Start-Sleep -Seconds $DelaySec
        }
    }
    return $false
}

function Wait-HttpReady {
    param(
        [string]$Url,
        [int]$Retries = 60,
        [int]$DelaySec = 2
    )
    for ($i = 1; $i -le $Retries; $i++) {
        try {
            $r = Invoke-WebRequest -Uri $Url -UseBasicParsing -TimeoutSec 5
            if ($r.StatusCode -ge 200 -and $r.StatusCode -lt 300) {
                return $true
            }
            if ($r.StatusCode -eq 503 -and $i -eq $Retries) {
                Write-Host "  Derniere reponse readiness : $($r.Content)" -ForegroundColor Yellow
            }
        } catch {
            if ($_.Exception.Response -and $i -eq $Retries) {
                try {
                    $stream = $_.Exception.Response.Content.ReadAsStringAsync().Result
                    if ($stream) {
                        Write-Host "  Derniere reponse readiness : $stream" -ForegroundColor Yellow
                    }
                } catch { }
            }
            Start-Sleep -Seconds $DelaySec
        }
    }
    return $false
}

Write-Host "== Bootstrap Docker Astral ==" -ForegroundColor Cyan
$composeFiles = Get-AstralCalculationComposeFiles -RepoRoot $repoRoot

Write-Host "`n[1/5] PostgreSQL"
docker compose --project-directory $repoRoot @composeFiles up -d --wait --wait-timeout 180 postgres
if ($LASTEXITCODE -ne 0) { throw "Démarrage PostgreSQL impossible." }
docker compose --project-directory $repoRoot @composeFiles exec -T postgres env -i PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin pg_isready -h /var/run/postgresql -p 5432 -U $env:POSTGRES_USER -d $env:POSTGRES_DB
if ($LASTEXITCODE -ne 0) { throw "PostgreSQL non prêt." }
Invoke-CalculationMigrations -RepoRoot $repoRoot -ComposeFiles $composeFiles -FromRevision $FromRevision
docker compose --project-directory $repoRoot @composeFiles up -d
if ($LASTEXITCODE -ne 0) { throw "Démarrage des services impossible." }

Write-Host "`n[2/5] Services live"
if (-not (Wait-HttpOk "$LlmUrl/health/live")) {
    throw "astral_llm_api inaccessible sur $LlmUrl"
}
if (-not (Wait-HttpOk "$CalculatorUrl/health/live")) {
    throw "astral_calculator_http inaccessible sur $CalculatorUrl"
}
Write-Host "  OK" -ForegroundColor Green

Write-Host "`n[3/5] Referentiels LLM (profils + modeles)"
Invoke-AstralCalculationDatabaseAction -Container $script:AstralCalculationContainer -Action {
    Sync-AstralLlmCatalog -RepoRoot $repoRoot
}
Write-Host "  OK" -ForegroundColor Green

Write-Host "`n[4/5] Reload astral_llm_api (catalogue en memoire)"
docker compose --project-directory $repoRoot @composeFiles restart astral_llm_api | Out-Null
if (-not (Wait-HttpReady "$LlmUrl/health/ready")) {
    throw @"
astral_llm_api /health/ready indisponible apres restart.
Causes frequentes :
  prompts manquants dans l'image (rebuild : docker compose up -d --build astral_llm_api)
  profils non charges (relancer l'etape 3)
  base PostgreSQL inaccessible
Verifier : Invoke-WebRequest $LlmUrl/health/ready -SkipHttpErrorCheck
"@
}
Write-Host "  OK" -ForegroundColor Green

Write-Host "`n[6/6] Etat reference calculateur"
$calcHeaders = New-AstralAuthHeaders -Service calculator
$ref = Invoke-AstralJson -Method Get -Uri "$CalculatorUrl/v1/reference/status" -Headers $calcHeaders
Write-Host ("  status={0}" -f $ref.status)
foreach ($key in @("zodiac_signs", "planets", "houses", "aspects", "rulesets", "ephemeris_path")) {
    $value = $ref.checks.$key
    $color = if ($value) { "Green" } else { "Red" }
    Write-Host ("  {0}: {1}" -f $key, $value) -ForegroundColor $color
}

if ($ref.status -ne "ready") {
    throw @"
Calculator reference data MISSING or ephemerides unavailable.
Actions possibles :
  verifier la revision SQL avec scripts/import_json_db_to_postgres.py
  verifier ./ephe/se-2026a contient des fichiers .se1 (volume ./ephe:/app/ephe:ro)
  redemarrer : docker compose up -d --build
"@
}

Write-Host "`nBootstrap termine." -ForegroundColor Green
