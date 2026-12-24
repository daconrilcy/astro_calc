param(
    [string]$BaseUrl = "http://127.0.0.1:8081",
    [string]$ApiKey = "",
    [string]$IdempotencyKey = ""
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "lib/astral_http_auth.ps1")
Import-AstralDotEnv -RepoRoot (Split-Path -Parent $PSScriptRoot)
$headers = New-AstralAuthHeaders -Service llm
if ($ApiKey) { $headers["X-API-Key"] = $ApiKey }
$status = Invoke-AstralHoroscopeRecipe -BaseUrl $BaseUrl -ServiceCode "horoscope_premium_daily_local_2h_slots" -Headers $headers -Fake -IdempotencyKey $IdempotencyKey
$status | ConvertTo-Json -Depth 80
