<#
.SYNOPSIS
    E2E full natal via POST /v1/jobs (natal_basic).

.EXAMPLE
    .\scripts\test_natal_from_birth_e2e.ps1
#>
param(
    [string]$LlmBase = "http://127.0.0.1:8081",
    [int]$PollTimeoutSec = 600,
    [int]$PollIntervalMs = 3000,
    [switch]$AllowRealProvider
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralRecipeHeaders -Headers (New-AstralAuthHeaders -Service llm)
if (-not $AllowRealProvider) { Assert-AstralRecipeFakeProvider -BaseUrl $LlmBase -Headers $headers }
$body = New-AstralRecipeNatalJob -ServiceCode natal_basic
$status = Invoke-AstralRecipeJob -BaseUrl $LlmBase -Headers $headers -Body $body -TimeoutSec $PollTimeoutSec -PollIntervalMs $PollIntervalMs
if ($status.result.reading_status -ne "available" -or $status.result.reading.status -ne "success" -or -not $status.result.calculation.calculation_result.chart_calculation_id) {
    throw "Résultat natal incomplet."
}
if ($status.result.reading.reading.schema_version -ne "natal_reading_v1") { throw "Contrat de lecture natal inattendu." }
if (-not $AllowRealProvider -and $status.result.reading.reading.quality.used_provider -ne "fake") { throw "Fournisseur fake attendu." }
Write-Host "Recette natal v2 réussie."
