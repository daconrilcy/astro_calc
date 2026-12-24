param(
    [string]$LlmUrl = "http://127.0.0.1:8081",
    [int]$ReadyTimeoutSec = 90,
    [int]$PollTimeoutSec = 300,
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot/lib/real_e2e_common.ps1"
$repoRoot = Initialize-E2E
Wait-E2EReady -BaseUrl $LlmUrl -ServiceName llm -TimeoutSec $ReadyTimeoutSec
$headers = New-AstralAuthHeaders -Service llm
$status = Invoke-AstralHoroscopeRecipe -BaseUrl $LlmUrl -ServiceCode "horoscope_premium_daily_local_2h_slots" -Headers $headers -TimeoutSec $PollTimeoutSec -OutputDir $OutputDir
$status.result.reading | ConvertTo-Json -Depth 80
