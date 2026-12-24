param(
    [string]$BaseUrl = "http://127.0.0.1:8081",
    [int]$TimeoutSec = 180,
    [string]$IdempotencyKey = "",
    [string]$AnchorDate = "2026-06-07",
    [string]$UseExistingChartCalculationId = "",
    [switch]$SubmitCatalogue,
    [switch]$StartStack,
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralAuthHeaders -Service llm
if ($SubmitCatalogue) { throw "Cette recette ne modifie pas la cible (SubmitCatalogue)." }
if ($StartStack) { throw "Cette recette ne modifie pas la cible (StartStack)." }
if ($UseExistingChartCalculationId) { throw "Un identifiant de thème existant exige la portée et le secret de sa création. Cette recette crée son propre thème." }
$status = Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_free_next_7_days_natal" -Headers $headers -Date $AnchorDate -IdempotencyKey $IdempotencyKey -TimeoutSec $TimeoutSec -OutputDir $OutputDir
$status | ConvertTo-Json -Depth 80
