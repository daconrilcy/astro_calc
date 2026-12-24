<#
.SYNOPSIS
    Runs real OpenAI certification for Premium 7-day horoscope V2.

.DESCRIPTION
    Loads .env, requires OPENAI_API_KEY, submits horoscope_premium_next_7_days_natal
    with target_language_code, and validates the V2 debug/writer contract plus the
    public reading envelope. Services must already be running with a real provider.

.EXAMPLE
    .\scripts\test_horoscope_premium_next_7_days_v2_openai.ps1

.EXAMPLE
    .\scripts\test_horoscope_premium_next_7_days_v2_openai.ps1 -Languages fr,en
#>
param(
    [string]$BaseUrl = "http://127.0.0.1:8081",
    [string[]]$Languages = @("fr", "en", "es", "de"),
    [int]$TimeoutSec = 600,
    [string]$AnchorDate = "2026-06-07",
    [string]$Timezone = "Europe/Paris",
    [string]$UseExistingChartCalculationId = "",
    [string]$OutputDir = "",
    [int]$PollSeconds = 5,
    [switch]$SubmitCatalogue
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralAuthHeaders -Service llm
if ($SubmitCatalogue) { throw "Cette recette ne modifie pas la cible (SubmitCatalogue)." }
if ($UseExistingChartCalculationId) { throw "Un identifiant de thème existant exige la portée et le secret de sa création. Cette recette crée son propre thème." }
foreach ($language in $Languages) {
    $status = Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_premium_next_7_days_natal" -Headers $headers -Date $AnchorDate -Timezone $Timezone -TimeoutSec $TimeoutSec -OutputDir $OutputDir -Language $language -PollSeconds $PollSeconds
    $status | ConvertTo-Json -Depth 80
}
