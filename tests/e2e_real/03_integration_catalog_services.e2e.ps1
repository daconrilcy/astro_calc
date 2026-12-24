param(
    [string]$LlmUrl = "http://127.0.0.1:8081",
    [int]$ReadyTimeoutSec = 90,
    [int]$PollTimeoutSec = 300
)

$ErrorActionPreference = "Stop"
. "$PSScriptRoot/lib/real_e2e_common.ps1"
$repoRoot = Initialize-E2E
$headers = New-AstralRecipeHeaders -Headers (New-AstralAuthHeaders -Service llm)
Wait-E2EReady -BaseUrl $LlmUrl -ServiceName llm -TimeoutSec $ReadyTimeoutSec
$catalog = Invoke-RestMethod -Uri "$LlmUrl/v1/services" -Headers $headers
$services = @($catalog.services | Where-Object { $_.availability -in @("active", "beta") -and $_.contracts.service_request -eq "integration_job_request_v2" })
if (-not $services.Count) { throw "Aucun service protégé disponible." }
$chart = New-AstralRecipeNatalChartId -BaseUrl $LlmUrl -Headers $headers -TimeoutSec $PollTimeoutSec
foreach ($service in $services) {
    $contract = Invoke-RestMethod -Uri "$LlmUrl/v1/services/$($service.service_code)/contract" -Headers $headers
    if ($contract.service_code -ne $service.service_code -or -not $contract.example_request) { throw "Exemple absent pour $($service.service_code)." }
    $body = $contract.example_request
    if ($service.service_code -like "horoscope_*") {
        $body.payload.chart_calculation_id = $chart
        $body = Complete-AstralRecipeJob -Body $body
    } elseif ($service.service_code -like "natal_*") {
        if ($service.service_code -eq "natal_simplified") {
            $body = New-AstralRecipeNatalJob -ServiceCode natal_simplified
        } else {
            $body = New-AstralRecipeNatalJob -ServiceCode natal_basic
            $body.service_code = $service.service_code
            $body.payload.request.selection.interpretation_profile_code = $service.interpretation_profile_code
        }
    } else { throw "Service protégé sans constructeur : $($service.service_code)." }
    $status = Invoke-AstralRecipeJob -BaseUrl $LlmUrl -Headers $headers -Body $body -TimeoutSec $PollTimeoutSec
    if ($status.result.reading_status -ne "available" -or -not $status.result.calculation -or -not $status.result.reading) {
        throw "Résultat indisponible pour $($service.service_code)."
    }
    Write-Host "OK $($service.service_code)"
}
