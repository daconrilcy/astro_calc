param(
    [string]$BaseUrl = "http://127.0.0.1:8081",
    [string]$ApiKey = "",
    [string]$IdempotencyKey = "",
    [string]$AnchorDate = "2026-06-07"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralAuthHeaders -Service llm
if ($ApiKey) { $headers["X-API-Key"] = $ApiKey }
$status = Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_premium_next_7_days_natal" -Headers $headers -Fake -Date $AnchorDate -IdempotencyKey $IdempotencyKey
$status | ConvertTo-Json -Depth 80
