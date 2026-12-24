# Helpers for protected integration-job recipes. A scope is shared by the
# natal job and every horoscope job which references its chart.
$script:AstralRecipeScope = $null
function Get-AstralRecipeFailureCode {
    param($Status)
    $code = [string]$Status.error.code
    if ($code -match '^[A-Z][A-Z0-9_]{0,63}$') { return $code }
    return "UNKNOWN"
}
function Assert-AstralRecipePublicProse {
    param($Value, [string]$Field = "", [string]$Parent = "")
    if ($Field -eq "source_snapshot_keys") {
        if ($Parent -notin @("best_windows", "watch_windows") -or $Value -isnot [array] -or -not $Value -or
            @($Value | Where-Object { $_ -isnot [string] -or [string]::IsNullOrWhiteSpace($_) }).Count -gt 0) {
            throw "Références de fenêtre absentes ou hors contrat."
        }
        return
    }
    if ($Field -in @("evidence_keys", "evidence_key")) { return }
    if ($Field -in @("service_code", "contract_version")) {
        if ($Value -isnot [string] -or [string]::IsNullOrWhiteSpace($Value)) { throw "Identifiant de contrat absent." }
        return
    }
    if ($Value -is [string]) {
        $editorialFields = @("title", "text", "theme", "tone", "reason", "best_for", "watch_point", "advice",
            "main", "best_use", "avoid", "recovery", "summary", "dominant_theme", "week_overview",
            "day_label", "slot_label", "label", "time_range_label", "trajectory", "description")
        if ($Field -in $editorialFields -and $Value -match 'slot:|raw_transits|source_snapshot|scan_plan|transit_exact|transit_active|moon_house_by_day|writer_request|interpretation_request|\b(?:natal_|fake_|theme_code|evidence_key|HOROSCOPE_)') {
            throw "Code technique dans le texte public."
        }
        return
    }
    if ($Value -is [System.Collections.IEnumerable] -and $Value -isnot [System.Collections.IDictionary]) {
        foreach ($item in $Value) { Assert-AstralRecipePublicProse -Value $item -Field $Field -Parent $Parent }
        return
    }
    if ($Value -is [pscustomobject]) {
        foreach ($property in $Value.PSObject.Properties) {
            if ($property.Name -match '^(raw_transits|scan_plan|writer_request|interpretation_request|source_snapshot)$') {
                throw "Champ interne dans la lecture publique."
            }
            Assert-AstralRecipePublicProse -Value $property.Value -Field $property.Name -Parent $Field
        }
    }
}
function New-AstralRecipeHeaders {
    param([hashtable]$Headers)
    if (-not $script:AstralRecipeScope) {
        $bytes = New-Object byte[] 32
        $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
        try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
        $script:AstralRecipeScope = @{
            "X-Tenant-Id" = "recipe-$([guid]::NewGuid().ToString('N'))"
            "X-Window-Resume-Secret" = ([BitConverter]::ToString($bytes)).Replace("-", "").ToLowerInvariant()
        }
    }
    $result = $Headers.Clone()
    $result.Remove("Authorization")
    foreach ($key in $script:AstralRecipeScope.Keys) { $result[$key] = $script:AstralRecipeScope[$key] }
    if ([string]::IsNullOrWhiteSpace($result["X-API-Key"])) { throw "ASTRAL_LLM_API_KEY requis pour la recette protégée." }
    return $result
}

function Complete-AstralRecipeJob {
    param($Body)
    $job = if ($Body -is [string]) { $Body | ConvertFrom-Json } else { $Body | ConvertTo-Json -Depth 80 | ConvertFrom-Json }
    $job | Add-Member -NotePropertyName contract_version -NotePropertyValue "integration_job_request_v2" -Force
    if ($job.service_code -like "horoscope_*") {
        $version = switch ($job.service_code) {
            "horoscope_free_daily" { "horoscope_daily_natal_request_v3" }
            "horoscope_basic_daily_natal_3_slots" { "horoscope_basic_daily_natal_request_v3" }
            "horoscope_premium_daily_local_2h_slots" { "horoscope_premium_daily_local_request_v3" }
            default { "horoscope_period_natal_request_v3" }
        }
        $job.payload | Add-Member -NotePropertyName request_contract_version -NotePropertyValue $version -Force
        $job.payload | Add-Member -NotePropertyName astrology_profile -NotePropertyValue $script:AstralRecipeSelection.astrology_profile -Force
        $job.payload | Add-Member -NotePropertyName reference_version_id -NotePropertyValue $script:AstralRecipeSelection.reference_version_id -Force
        if ($version -eq "horoscope_premium_daily_local_request_v3") {
            $job.payload | Add-Member -NotePropertyName location -NotePropertyValue @{ latitude = 48.8566; longitude = 2.3522 } -Force
            $job.payload | Add-Member -NotePropertyName house_system -NotePropertyValue "placidus" -Force
        }
    }
    return $job
}

function New-AstralRecipeNatalChartId {
    param([string]$BaseUrl, [hashtable]$Headers, [int]$TimeoutSec = 600, [switch]$Fake)
    $fixture = Join-Path $PSScriptRoot "../../contracts/integration/examples/natal_calculation_request_v2.paris_1990.json"
    $payload = Get-Content -LiteralPath $fixture -Raw | ConvertFrom-Json
    $payload.projection_level = "compact"
    $payload.request.selection | Add-Member -NotePropertyName interpretation_profile_code -NotePropertyValue "natal_basic" -Force
    $script:AstralRecipeSelection = $payload.request.selection
    $job = @{
        contract_version = "integration_job_request_v2"
        service_code = "natal_basic"
        payload = $payload
        user_language = "fr"
        audience_level = "beginner"
    }
    $submitHeaders = $Headers.Clone()
    $submitHeaders["Idempotency-Key"] = "recipe-natal-$([guid]::NewGuid().ToString('N'))"
    $response = Invoke-WebRequest -Method Post -Uri "$BaseUrl/v1/jobs" -Headers $submitHeaders -ContentType "application/json" -Body ($job | ConvertTo-Json -Depth 80) -UseBasicParsing
    if ([int]$response.StatusCode -ne 202) { throw "Natal submit HTTP $($response.StatusCode), expected 202." }
    $accepted = $response.Content | ConvertFrom-Json
    if (-not $accepted.run_id) { throw "Natal submit missing run_id." }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $status = Invoke-RestMethod -Method Get -Uri "$BaseUrl/v1/jobs/$($accepted.run_id)" -Headers $Headers
        if ($status.status -eq "completed") {
            $id = [string]$status.result.calculation.calculation_result.chart_calculation_id
            $provider = [string]$status.result.reading.reading.quality.used_provider
            if (-not $provider -or ($Fake -and $provider -ne "fake") -or (-not $Fake -and $provider -eq "fake")) {
                throw "Fournisseur du thème de préparation inattendu."
            }
            if ($status.result.reading_status -ne "available" -or [string]::IsNullOrWhiteSpace($id)) {
                throw "Natal job completed without an available reading and chart identifier."
            }
            return $id
        }
        if ($status.status -in @("failed", "safety_rejected", "cancelled", "expired")) {
            throw "Natal job terminé avec $($status.status), code=$(Get-AstralRecipeFailureCode $status)."
        }
        Start-Sleep -Seconds 2
    }
    throw "Timeout waiting for natal job $($accepted.run_id)."
}

function Assert-AstralRecipeFakeProvider {
    param([string]$BaseUrl, [hashtable]$Headers)
    $capabilities = Invoke-RestMethod -Method Get -Uri "$BaseUrl/v1/providers" -Headers $Headers
    if (-not $capabilities.fake_enabled -or $capabilities.default_provider -ne "fake") {
        throw "Recette fake refusée : fournisseur global fake non configuré."
    }
    if (-not $capabilities.models -or @($capabilities.models | Where-Object { $_.provider -ne "fake" }).Count -gt 0) {
        throw "Recette fake refusée : seuls les modèles fake doivent être enregistrés."
    }
}
function Invoke-AstralHoroscopeRecipe {
    param(
        [string]$BaseUrl, [string]$ServiceCode, [hashtable]$Headers,
        [string]$Date = "2026-06-06", [string]$Timezone = "Europe/Paris",
        [string]$Language = "fr", [string]$Audience = "beginner",
        [int]$TimeoutSec = 600, [int]$PollSeconds = 3,
        [string]$IdempotencyKey = "", [switch]$Fake, [string]$OutputDir = ""
    )
    $Headers = New-AstralRecipeHeaders -Headers $Headers
    if (-not $Fake -and -not $OutputDir) {
        $OutputDir = Join-Path $PSScriptRoot "../../output/$ServiceCode"
    }
    $catalog = Invoke-RestMethod -Method Get -Uri "$BaseUrl/v1/services/$ServiceCode/contract" -Headers $Headers
    if ($catalog.service_code -ne $ServiceCode -or $catalog.contracts.service_request -ne "integration_job_request_v2") {
        throw "Contrat de service protégé absent pour $ServiceCode."
    }
    if ($Fake) {
        Assert-AstralRecipeFakeProvider -BaseUrl $BaseUrl -Headers $Headers
    } else {
        $providers = Invoke-RestMethod -Method Get -Uri "$BaseUrl/v1/providers" -Headers $Headers
        if (-not $providers.default_provider -or $providers.default_provider -eq "fake") {
            throw "La recette réelle requiert un fournisseur réel configuré."
        }
    }
    $chart = New-AstralRecipeNatalChartId -BaseUrl $BaseUrl -Headers $Headers -TimeoutSec $TimeoutSec -Fake:$Fake
    $payload = @{
        timezone = $Timezone; target_language = $Language
        chart_calculation_id = $chart; audience_level = "general"
    }
    if ($ServiceCode -like "*next_7_days*") { $payload.anchor_date = $Date }
    else { $payload.date = $Date }
    if ($ServiceCode -eq "horoscope_premium_daily_local_2h_slots") {
        $payload.location = @{ latitude = 48.8566; longitude = 2.3522; label = "Paris" }
        $payload.detail_level = "premium_rich"
    }
    $body = Complete-AstralRecipeJob -Body @{
        service_code = $ServiceCode; payload = $payload
        user_language = $Language; audience_level = $Audience
    }
    if (-not $IdempotencyKey) { $IdempotencyKey = "recipe-horoscope-$([guid]::NewGuid().ToString('N'))" }
    $jobHeaders = $Headers.Clone()
    $jobHeaders["Idempotency-Key"] = $IdempotencyKey
    $response = Invoke-WebRequest -Method Post -Uri "$BaseUrl/v1/jobs" -Headers $jobHeaders -ContentType "application/json" -Body ($body | ConvertTo-Json -Depth 80) -UseBasicParsing
    if ([int]$response.StatusCode -ne 202) { throw "Soumission horoscope : HTTP $($response.StatusCode), 202 attendu." }
    $accepted = $response.Content | ConvertFrom-Json
    if (-not $accepted.run_id) { throw "Soumission sans run_id." }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $status = Invoke-RestMethod -Method Get -Uri "$BaseUrl/v1/jobs/$($accepted.run_id)" -Headers $Headers
        if ($status.status -eq "completed") {
            $reading = $status.result.reading
            $expected = if ($ServiceCode -like "*next_7_days*") { "horoscope_period_response" } else { "horoscope_response" }
            if ($status.result.reading_status -ne "available" -or $reading.contract_version -ne $expected -or $reading.service_code -ne $ServiceCode) {
                throw "Contrat ou service de lecture horoscope inattendu."
            }
            if ($Fake -and $reading.quality.provider -ne "fake") { throw "Fournisseur fake attendu." }
            if (-not $Fake -and (-not $reading.quality.provider -or $reading.quality.provider -eq "fake")) { throw "Fournisseur réel attendu." }
            if (-not $status.result.calculation -or -not $reading.quality) { throw "Calcul ou qualité absent." }
            if ($ServiceCode -like "*next_7_days*") {
                if (-not $reading.period_resolution -or -not $reading.evidence_summary -or -not $reading.watch_summary) {
                    throw "Résolution de période ou preuves absentes."
                }
            } elseif (-not $reading.summary) {
                throw "Résumé quotidien absent."
            } elseif ($ServiceCode -eq "horoscope_free_daily" -and (-not $reading.advice -or -not $reading.watch_point -or -not $reading.evidence_keys)) {
                throw "Conseil, vigilance ou preuves absents."
            } elseif ($ServiceCode -eq "horoscope_basic_daily_natal_3_slots" -and (@($reading.slots).Count -ne 3 -or -not $reading.evidence_summary)) {
                throw "Trois créneaux et leurs preuves sont attendus."
            }
            if ($ServiceCode -eq "horoscope_premium_daily_local_2h_slots" -and @($reading.timeline).Count -ne 12) {
                throw "Douze créneaux attendus."
            }
            if ($ServiceCode -eq "horoscope_premium_daily_local_2h_slots" -and (-not $reading.best_slots -or -not $reading.watch_slots)) {
                throw "Créneaux recommandés ou de vigilance absents."
            }
            if ($ServiceCode -like "*next_7_days*natal" -and $ServiceCode -notlike "*free*") {
                if (@($reading.daily_timeline).Count -ne 7) { throw "Sept journées attendues." }
            }
            if ($ServiceCode -eq "horoscope_premium_next_7_days_natal") {
                foreach ($window in @($reading.best_windows) + @($reading.watch_windows)) {
                    if ($null -eq $window -or -not $window.source_snapshot_keys -or
                        @($window.source_snapshot_keys | Where-Object { [string]::IsNullOrWhiteSpace([string]$_) }).Count -gt 0) {
                        throw "Références de fenêtre requises."
                    }
                }
            }
            Assert-AstralRecipePublicProse -Value $reading
            if ($OutputDir) {
                New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
                $status | ConvertTo-Json -Depth 80 | Set-Content -LiteralPath (Join-Path $OutputDir "$ServiceCode-$($accepted.run_id).json") -Encoding utf8
                $lines = [System.Collections.Generic.List[string]]::new()
                $lines.Add("# $ServiceCode")
                if ($reading.summary.title) { $lines.Add("## $($reading.summary.title)") }
                if ($reading.summary.text) { $lines.Add([string]$reading.summary.text) }
                if ($reading.advice -is [string]) { $lines.Add("Conseil : $($reading.advice)") }
                if ($reading.watch_point) { $lines.Add("Vigilance : $($reading.watch_point)") }
                foreach ($entry in @($reading.slots) + @($reading.timeline) + @($reading.daily_timeline)) {
                    if ($entry) { $lines.Add(($entry | ConvertTo-Json -Depth 10)) }
                }
                if ($lines.Count -eq 1) { $lines.Add(($reading | ConvertTo-Json -Depth 40)) }
                $lines | Set-Content -LiteralPath (Join-Path $OutputDir "$ServiceCode-$($accepted.run_id).md") -Encoding utf8
            }
            if ($Fake) {
                $replay = Invoke-RestMethod -Method Post -Uri "$BaseUrl/v1/jobs" -Headers $jobHeaders -ContentType "application/json" -Body ($body | ConvertTo-Json -Depth 80)
                if ($replay.run_id -ne $accepted.run_id) { throw "Le rejeu a changé de run_id." }
            }
            return $status
        }
        if ($status.status -in @("failed", "safety_rejected", "cancelled", "expired")) {
            throw "Job horoscope terminé avec $($status.status), code=$(Get-AstralRecipeFailureCode $status)."
        }
        $delay = if ($status.poll_after_ms -gt 0) { [int]$status.poll_after_ms } else { $PollSeconds * 1000 }
        Start-Sleep -Milliseconds $delay
    }
    throw "Délai dépassé pour le job horoscope $($accepted.run_id)."
}
function Invoke-AstralCalculationWindow {
    param([string]$Uri, [hashtable]$Headers, $Body, [int]$TimeoutSec = 600)
    $scope = New-AstralRecipeHeaders -Headers $Headers
    $scope["Idempotency-Key"] = "recipe-window-$([guid]::NewGuid().ToString('N'))"
    $json = $Body | ConvertTo-Json -Depth 80
    $previousCursor = 0
    $progressTotal = $null
    $progressBlocks = 0
    $path = ([System.Uri]$Uri).AbsolutePath
    $gateway = $path.StartsWith("/v2/natal/", [System.StringComparison]::Ordinal)
    $progressVersion = if ($gateway) { "natal_calculation_progress_v1" } else { "calculation_progress_v1" }
    while ($true) {
        $response = Invoke-WebRequest -Method Post -Uri $Uri -Headers $scope -ContentType "application/json" -Body $json -UseBasicParsing -SkipHttpErrorCheck -TimeoutSec $TimeoutSec
        $data = $response.Content | ConvertFrom-Json
        if ([int]$response.StatusCode -ne 202) {
            if ([int]$response.StatusCode -eq 200 -and $null -ne $progressTotal) {
                $observed = if ($gateway) { $data.calculation.result.facts.observed_seconds } else { $data.result.facts.observed_seconds }
                if ($null -eq $observed -or $observed -ne $progressTotal) {
                    throw "La reponse finale ne couvre pas le total annonce."
                }
            }
            return [ordered]@{ StatusCode = [int]$response.StatusCode; Body = $data; Ok = ([int]$response.StatusCode -eq 200); Raw = $response.Content; ProgressBlocks = $progressBlocks }
        }
        if ($data.result -or $data.reading) { throw "Une progression ne doit contenir aucun résultat partiel." }
        $instruction = $data.resume_instruction
        $expectedHeaders = @("idempotency-key", "x-window-resume-secret", "x-window-resume")
        if ($data.contract_version -ne $progressVersion -or $data.status -ne "progress" -or
            $data.resume -ne $true -or $instruction.method -ne "POST" -or $instruction.path -ne $path -or
            $instruction.body -ne "unchanged" -or $instruction.resume_header_value -ne "true" -or
            @($instruction.headers).Count -ne 3 -or
            @($expectedHeaders | Where-Object { $_ -notin @($instruction.headers) }).Count -ne 0 -or
            $data.cursor -le $previousCursor -or $data.cursor -ge $data.total -or
            ($null -ne $progressTotal -and $data.total -ne $progressTotal)) {
            throw "Progression de fenêtre invalide."
        }
        $previousCursor = $data.cursor
        $progressTotal = $data.total
        $progressBlocks++
        $scope["X-Window-Resume"] = "true"
        Start-Sleep -Milliseconds 250
    }
}
function New-AstralRecipeSimplifiedRequest {
    param($Birth, [string]$Version = "astro_simplified_natal_request_v2")
    $precision = @{ precision = "unknown" }
    if ($Birth.time) {
        $precision = @{ precision = "exact"; time = $Birth.time }
        if ($Birth.timezone) { $precision.timezone = $Birth.timezone }
    } elseif ($Birth.timezone) { $precision.timezone = $Birth.timezone }
    $inputData = @{
        date = $Birth.date; precision = $precision
        systems = @{ zodiacal_reference_system = "tropical"; coordinate_reference_system = "geocentric"; house_system = "placidus" }
    }
    if ($Birth.location) {
        $inputData.location = @{ latitude_deg = $Birth.location.latitude; longitude_deg = $Birth.location.longitude }
    }
    return @{
        request_contract_version = $Version; calculation_type = "natal"; projection_level = "compact"; language_code = "fr"
        request = @{
            selection = @{ astrology_profile = "traditional"; reference_version_id = 2; interpretation_profile_code = "natal_simplified" }
            input = $inputData
        }
    }
}
function Invoke-AstralRecipeJob {
    param([string]$BaseUrl, [hashtable]$Headers, $Body, [int]$TimeoutSec = 600, [string]$IdempotencyKey = "", [int]$PollIntervalMs = 2000)
    if (-not $IdempotencyKey) { $IdempotencyKey = "recipe-$([guid]::NewGuid().ToString('N'))" }
    $submitHeaders = $Headers.Clone()
    $submitHeaders["Idempotency-Key"] = $IdempotencyKey
    $response = Invoke-WebRequest -Method Post -Uri "$BaseUrl/v1/jobs" -Headers $submitHeaders -ContentType "application/json" -Body ($Body | ConvertTo-Json -Depth 80) -UseBasicParsing
    if ([int]$response.StatusCode -ne 202) { throw "Soumission attendue HTTP 202." }
    $accepted = $response.Content | ConvertFrom-Json
    if (-not $accepted.run_id) { throw "run_id absent." }
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $status = Invoke-RestMethod -Method Get -Uri "$BaseUrl/v1/jobs/$($accepted.run_id)" -Headers $Headers
        if ($status.status -eq "completed") { return $status }
        if ($status.status -in @("failed", "safety_rejected", "cancelled", "expired")) {
            throw "Job terminé avec $($status.status), code=$(Get-AstralRecipeFailureCode $status)."
        }
        $delay = if ($status.poll_after_ms -gt 0) { [int]$status.poll_after_ms } else { $PollIntervalMs }
        Start-Sleep -Milliseconds $delay
    }
    throw "Délai dépassé pour le job $($accepted.run_id)."
}
function New-AstralRecipeNatalJob {
    param([ValidateSet("natal_basic", "natal_simplified")][string]$ServiceCode = "natal_basic")
    if ($ServiceCode -eq "natal_simplified") {
        $payload = New-AstralRecipeSimplifiedRequest -Birth @{ date = "1990-06-15"; time = "14:30:00"; timezone = "Europe/Paris"; location = @{ latitude = 48.8566; longitude = 2.3522 } }
    } else {
        $fixture = Join-Path $PSScriptRoot "../../contracts/integration/examples/natal_calculation_request_v2.paris_1990.json"
        $payload = Get-Content -LiteralPath $fixture -Raw | ConvertFrom-Json
        $payload.projection_level = "compact"
        $payload.request.selection | Add-Member -NotePropertyName interpretation_profile_code -NotePropertyValue $ServiceCode -Force
    }
    return @{ contract_version = "integration_job_request_v2"; service_code = $ServiceCode; payload = $payload; user_language = "fr"; audience_level = "beginner" }
}
