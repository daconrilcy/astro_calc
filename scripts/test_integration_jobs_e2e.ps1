<#
.SYNOPSIS
    E2E jobs d'intégration — natal_simplified pilote (status=queued partout).

.EXAMPLE
    .\scripts\test_integration_jobs_e2e.ps1

.EXAMPLE
    .\scripts\test_integration_jobs_e2e.ps1 -AllowRealProvider
#>
param(
    [string]$LlmBase = "http://127.0.0.1:8081",
    [int]$PollTimeoutSec = 300,
    [int]$PollIntervalMs = 2000,
    [switch]$AllowRealProvider
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralRecipeHeaders -Headers (New-AstralAuthHeaders -Service llm)

if (-not $AllowRealProvider) { Assert-AstralRecipeFakeProvider -BaseUrl $LlmBase -Headers $headers }
$services = Invoke-RestMethod -Uri "$LlmBase/v1/services" -Headers $headers
$svc = @($services.services | Where-Object { $_.service_code -eq "natal_simplified" })[0]
if ($svc.availability -notin @("active", "beta")) { throw "natal_simplified indisponible." }
$contract = Invoke-RestMethod -Uri "$LlmBase/v1/services/natal_simplified/contract" -Headers $headers
if ($contract.contracts.payload -ne "astro_simplified_natal_request_v2") { throw "Contrat simplifié inattendu." }
$body = New-AstralRecipeNatalJob -ServiceCode natal_simplified
$key = "recipe-simplified-$([guid]::NewGuid().ToString('N'))"
$status = Invoke-AstralRecipeJob -BaseUrl $LlmBase -Headers $headers -Body $body -TimeoutSec $PollTimeoutSec -IdempotencyKey $key -PollIntervalMs $PollIntervalMs
if ($status.result.reading_status -ne "available" -or $status.result.reading.status -ne "success") { throw "Lecture simplifiée absente." }
if (-not $AllowRealProvider -and $status.result.reading.reading.quality.used_provider -ne "fake") { throw "Fournisseur fake attendu." }
$replayHeaders = $headers.Clone()
$replayHeaders["Idempotency-Key"] = $key
$replay = Invoke-RestMethod -Method Post -Uri "$LlmBase/v1/jobs" -Headers $replayHeaders -ContentType "application/json" -Body ($body | ConvertTo-Json -Depth 80)
if ($replay.run_id -ne $status.run_id) { throw "Le rejeu a changé de run_id." }
$changed = $body | ConvertTo-Json -Depth 80 | ConvertFrom-Json
$changed.payload.request.input.date = "1990-06-16"
$conflict = Invoke-WebRequest -Method Post -Uri "$LlmBase/v1/jobs" -Headers $replayHeaders -ContentType "application/json" -Body ($changed | ConvertTo-Json -Depth 80) -SkipHttpErrorCheck
if ([int]$conflict.StatusCode -ne 409) { throw "Conflit d'idempotence attendu, HTTP $($conflict.StatusCode)." }
Write-Host "Recette jobs simplifié v2 et idempotence réussie."
