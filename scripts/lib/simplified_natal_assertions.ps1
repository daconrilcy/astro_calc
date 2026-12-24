# Assertions partagees pour les tests natal simplifie (calculateur + lecture).

function Resolve-AstralCalculatorBaseForHost {
    param([string]$CalculatorBase = "")

    if (-not [string]::IsNullOrWhiteSpace($CalculatorBase)) {
        return $CalculatorBase.TrimEnd('/')
    }
    $hostName = if ($env:ASTRAL_CALCULATOR_HOST) { $env:ASTRAL_CALCULATOR_HOST } else { "127.0.0.1" }
    $port = if ($env:ASTRAL_CALCULATOR_PORT) { $env:ASTRAL_CALCULATOR_PORT } else { "8080" }
    return "http://${hostName}:$port"
}

function Resolve-AstralLlmBaseForHost {
    param([string]$LlmBase = "")

    if (-not [string]::IsNullOrWhiteSpace($LlmBase)) {
        return $LlmBase.TrimEnd('/')
    }
    $hostName = if ($env:ASTRAL_LLM_HOST) { $env:ASTRAL_LLM_HOST } else { "127.0.0.1" }
    $port = if ($env:ASTRAL_LLM_PORT) { $env:ASTRAL_LLM_PORT } else { "8081" }
    return "http://${hostName}:$port"
}

function Test-AstralLlmUsesDockerOrchestration {
    param([string]$LlmBase)

    try {
        $uri = [Uri]$LlmBase.TrimEnd('/')
    } catch {
        return $false
    }

    $localHosts = @("127.0.0.1", "localhost", "::1")
    $expectedPort = if ($env:ASTRAL_LLM_PORT) { [int]$env:ASTRAL_LLM_PORT } else { 8081 }
    return ($uri.Host -in $localHosts) -and ($uri.Port -eq $expectedPort)
}

function Test-AstralOrchestrationEnvIssue {
    param([string]$LlmBase)

    if (Test-AstralLlmUsesDockerOrchestration -LlmBase $LlmBase) {
        return $null
    }
    if (-not [string]::IsNullOrWhiteSpace($env:ASTRAL_CALCULATOR_HOST) -and -not [string]::IsNullOrWhiteSpace($env:ASTRAL_CALCULATOR_PORT)) {
        return $null
    }
    return @"
Orchestration LLM impossible sans ASTRAL_CALCULATOR_HOST/PORT dans .env (cargo run local).
Definissez ASTRAL_CALCULATOR_HOST=127.0.0.1 et ASTRAL_CALCULATOR_PORT=8080, ou utilisez Docker Compose (http://127.0.0.1:8081).
"@
}

function Get-SimplifiedWordCount {
    param([string]$Text)
    if ([string]::IsNullOrWhiteSpace($Text)) { return 0 }
    return [regex]::Matches($Text, '\S+').Count
}

function Invoke-AstralHttpWithStatus {
    param(
        [string]$Method,
        [string]$Uri,
        [hashtable]$Headers,
        $Body = $null,
        [int]$TimeoutSec = 120
    )

    $jsonBody = $null
    if ($null -ne $Body) {
        $jsonBody = if ($Body -is [string]) { $Body } else { $Body | ConvertTo-Json -Depth 40 }
    }

    $iwrParams = @{
        Method          = $Method
        Uri             = $Uri
        Headers         = $Headers
        ContentType     = "application/json"
        TimeoutSec      = $TimeoutSec
        UseBasicParsing = $true
    }
    if ($null -ne $jsonBody) { $iwrParams.Body = $jsonBody }

    $supportsSkip = (Get-Command Invoke-WebRequest).Parameters.ContainsKey("SkipHttpErrorCheck")
    if ($supportsSkip) {
        $iwrParams.SkipHttpErrorCheck = $true
    }

    try {
        $response = Invoke-WebRequest @iwrParams
        $parsed = $null
        if ($response.Content) {
            $parsed = $response.Content | ConvertFrom-Json
        }
        return [ordered]@{
            Ok         = ([int]$response.StatusCode -ge 200 -and [int]$response.StatusCode -lt 300)
            StatusCode = [int]$response.StatusCode
            Body       = $parsed
            Raw        = $response.Content
        }
    } catch {
        $status = 0
        $raw = if ($_.ErrorDetails.Message) { $_.ErrorDetails.Message } else { $_.Exception.Message }
        if ($_.Exception.Response) {
            try { $status = [int]$_.Exception.Response.StatusCode } catch { }
        }
        $parsed = $null
        if (-not [string]::IsNullOrWhiteSpace($raw)) {
            try { $parsed = $raw | ConvertFrom-Json } catch { $parsed = $raw }
        }
        return [ordered]@{
            Ok         = $false
            StatusCode = $status
            Body       = $parsed
            Raw        = $raw
        }
    }
}

function Test-AstralServiceReady {
    param(
        [string]$BaseUrl,
        [hashtable]$Headers,
        [string]$ReadyPath = "/health/ready",
        [int]$TimeoutSec = 120,
        [int]$IntervalSec = 2
    )

    $uri = "{0}{1}" -f $BaseUrl.TrimEnd("/"), $ReadyPath
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        try {
            $null = Invoke-RestMethod -Method Get -Uri $uri -Headers $Headers -TimeoutSec 10
            return $true
        } catch {
            Start-Sleep -Seconds $IntervalSec
        }
    }
    throw "Service non pret : $uri (${TimeoutSec}s)"
}

function Get-SimplifiedReadingContent {
    param($ApiResponse)

    if ($null -eq $ApiResponse) { return $null }
    if ($ApiResponse.reading.reading) { return $ApiResponse.reading.reading }
    if ($ApiResponse.reading.chapters) { return $ApiResponse.reading }
    return $null
}

function Assert-SimplifiedCalculatorResponse {
    param($Response, $Case)
    $failures = [System.Collections.Generic.List[string]]::new()
    if (-not $Response) { $failures.Add("Réponse vide."); return ,$failures }
    if ($Response.response_contract_version -ne "astro_simplified_natal_response_v2") {
        $failures.Add("Contrat de réponse inattendu.")
    }
    if ($Response.status -eq "complete") {
        if (-not $Response.result) { $failures.Add("Résultat de fenêtre absent.") }
        if ($Response.reading) { $failures.Add("Lecture inattendue dans le calcul.") }
        $window = $Response.result
        $expectedPrecision = if ($Case.WindowSeconds) { "approximate" } else { "unknown" }
        if ($window.precision.precision -ne $expectedPrecision -or $window.resolution_seconds -ne 1 -or -not $window.window -or -not $window.simplified) {
            $failures.Add("Fenêtre simplifiée ou résolution à la seconde absente.")
            return ,$failures
        }
        [long]$seconds = 0
        $previousEnd = $null
        foreach ($segment in $window.window) {
            $start = ([DateTimeOffset]$segment.start).ToUnixTimeSeconds()
            $end = ([DateTimeOffset]$segment.end).ToUnixTimeSeconds()
            if ($end -le $start -or ($null -ne $previousEnd -and $start -le $previousEnd)) {
                $failures.Add("Segments UTC invalides ou non disjoints.")
            }
            $seconds += $end - $start
            $previousEnd = $end
        }
        if ($seconds -le 0 -or $window.facts.observed_seconds -ne $seconds) {
            $failures.Add("Toutes les secondes admissibles doivent être observées.")
        }
        if ($Case.WindowSeconds -and $seconds -ne $Case.WindowSeconds) {
            $failures.Add("Durée de fenêtre inattendue.")
        }
        if ($Case.Request.request.input.precision.timezone -eq "Europe/Paris" -and $seconds -ne 86400) {
            $failures.Add("La journée locale de référence doit couvrir 86400 secondes.")
        }
        if ($window.facts.first_second -ne ([DateTimeOffset]$window.window[0].start).ToUnixTimeSeconds() -or
            $window.facts.last_second -ne ($previousEnd - 1)) {
            $failures.Add("Bornes des faits incohérentes avec la fenêtre.")
        }
        return ,$failures
    }
    $payload = $Response.simplified_payload.payload
    if ($Response.computed_scope -ne $Case.ExpectedScope) {
        $failures.Add("Scope $($Response.computed_scope), attendu $($Case.ExpectedScope).")
    }
    if ($payload.input_precision_level -ne $Case.ExpectedInputPrecision) {
        $failures.Add("Précision inattendue : $($payload.input_precision_level).")
    }
    if ($Response.simplified_payload.payload_contract -ne "natal_simplified_structured_v1") {
        $failures.Add("Contrat de contenu simplifié inattendu.")
    }
    foreach ($feature in $Case.ExpectedExcluded) {
        if ($payload.excluded_features -notcontains $feature) { $failures.Add("Exclusion absente : $feature.") }
    }
    foreach ($code in $Case.ExpectedLimitations) {
        if (@($Response.limitations | ForEach-Object { $_.code }) -notcontains $code) {
            $failures.Add("Limitation absente : $code.")
        }
    }
    if ($Response.llm_payload.profile_code -ne "natal_simplified") { $failures.Add("Profil simplifié absent.") }
    foreach ($ambiguous in @($Response.ambiguous_facts)) {
        if ($ambiguous -and $Response.llm_payload.allowed_fact_codes -contains "$($ambiguous.object_code).sign") {
            $failures.Add("Signe ambigu autorisé à tort : $($ambiguous.object_code).")
        }
    }
    if ($Case.MinPositionCount -and @($Response.sign_facts).Count -lt $Case.MinPositionCount) {
        $failures.Add("Positions stables insuffisantes.")
    }
    return ,$failures
}

function Assert-SimplifiedReadingResponse {
    param(
        $ApiResponse,
        $Case,
        [int]$MinWordsPerChapter = 30,
        [switch]$StrictOpenAiQuality
    )

    $failures = [System.Collections.Generic.List[string]]::new()

    if ($null -eq $ApiResponse) {
        $failures.Add("Reponse lecture vide.")
        return ,$failures
    }

    if ($ApiResponse.reading_completeness -ne "partial") {
        $failures.Add("reading_completeness=$($ApiResponse.reading_completeness) attendu=partial")
    }
    if (-not $ApiResponse.run_id) {
        $failures.Add("run_id manquant")
    }

    if ($ApiResponse.reading.status -ne "success") {
        $code = if ($ApiResponse.reading.error.code) { $ApiResponse.reading.error.code } else { "?" }
        $msg = if ($ApiResponse.reading.error.message) { $ApiResponse.reading.error.message } else { "" }
        $failures.Add("reading.status=$($ApiResponse.reading.status) $code $msg")
        return ,$failures
    }

    $calcFailures = Assert-SimplifiedCalculatorResponse -Response $ApiResponse.calculation -Case $Case
    foreach ($f in $calcFailures) { $failures.Add("calculation: $f") }

    $content = Get-SimplifiedReadingContent -ApiResponse $ApiResponse
    if ($null -eq $content) {
        $failures.Add("contenu reading illisible")
        return ,$failures
    }

    if ($content.schema_version -ne "natal_reading_v1") {
        $failures.Add("schema_version=$($content.schema_version)")
    }
    if (@($content.chapters).Count -lt 1) {
        $failures.Add("chapters vide")
    }

    $allText = @()
    foreach ($ch in @($content.chapters)) {
        $words = Get-SimplifiedWordCount -Text $ch.body
        if ($words -lt $MinWordsPerChapter) {
            $failures.Add("$($ch.code) mots=$words min=$MinWordsPerChapter")
        }
        $allText += $ch.body
        $allText += $ch.title
    }
    if ($content.summary) {
        $allText += $content.summary.short_text
        $allText += $content.summary.title
    }

    $joined = ($allText -join " ").ToLowerInvariant()
    if ($joined -match "degraded|d[eé]grad[eé]e") {
        $failures.Add("wording interdit degraded detecte")
    }

    if ($Case.ExpectedExcluded -contains "ascendant") {
        if ($joined -match "ascendant (en|est|du |de la |:) (b[eé]lier|taureau|g[eé]meaux|cancer|lion|vierge|balance|scorpion|sagittaire|capricorne|verseau|poissons)") {
            $failures.Add("affirmation ascendant par signe detectee (scope sans angles)")
        }
    }

    $profileExcluded = @($ApiResponse.calculation.llm_payload.profile_excluded_feature_codes)
    if ($profileExcluded -contains "ascendant") {
        if ($joined -match "ascendant (en|est|du |de la |:) (b[eé]lier|taureau|g[eé]meaux|cancer|lion|vierge|balance|scorpion|sagittaire|capricorne|verseau|poissons)") {
            $failures.Add("affirmation ascendant par signe alors que le profil l'exclut")
        }
    }

    $allowedBasis = @($ApiResponse.calculation.llm_payload.allowed_astro_basis_fact_ids)
    foreach ($ch in @($content.chapters)) {
        foreach ($basis in @($ch.astro_basis)) {
            if ($basis.fact_id -and $allowedBasis -notcontains $basis.fact_id) {
                $failures.Add("astro_basis.fact_id hors whitelist: $($basis.fact_id)")
            }
        }
    }

    if ($Case.AssertMoonAmbiguity) {
        $moonBlocked = $ApiResponse.calculation.llm_payload.blocked_interpretation_fact_codes -contains "moon.sign"
        if ($moonBlocked -and $joined -match "lune (en|est) (b[eé]lier|taureau|g[eé]meaux|cancer|lion|vierge|balance|scorpion|sagittaire|capricorne|verseau|poissons)") {
            $failures.Add("signe lunaire affirme alors que moon.sign est bloque")
        }
    }

    if ($Case.AssertSunAmbiguity) {
        $sunBlocked = $ApiResponse.calculation.llm_payload.blocked_interpretation_fact_codes -contains "sun.sign"
        if ($sunBlocked -and $joined -match "soleil (en|est) (b[eé]lier|taureau|g[eé]meaux|cancer|lion|vierge|balance|scorpion|sagittaire|capricorne|verseau|poissons)") {
            $failures.Add("signe solaire affirme alors que sun.sign est bloque")
        }
    }

    if ($Case.ExpectAmbiguousChapter) {
        $codes = @($content.chapters | ForEach-Object { $_.code })
        if ($codes -notcontains "ambiguous_core_identity") {
            $failures.Add("chapitre ambiguous_core_identity attendu, recu: $($codes -join ', ')")
        }
        if ($codes -contains "identity") {
            $failures.Add("chapitre identity standard interdit quand sun.sign est ambigu")
        }
    }

    $scriptText = $allText -join " "
    if ($content.legal -and $content.legal.disclaimer) {
        $scriptText += " " + $content.legal.disclaimer
    }
    if ($scriptText -match '[\u0900-\u097F]') {
        $failures.Add("script devanagari detecte dans la lecture fr")
    }

    if ($content.legal -and -not $content.legal.disclaimer) {
        $failures.Add("disclaimer legal manquant")
    }

    if ($StrictOpenAiQuality) {
        $script:SimplifiedLastStrictWarnings = @()
        $strict = Assert-SimplifiedStrictOpenAiQuality -ApiResponse $ApiResponse -Content $content
        foreach ($f in @($strict.Failures)) { $failures.Add("strict: $f") }
        if ($strict.Warnings) {
            $script:SimplifiedLastStrictWarnings = @($strict.Warnings)
        }
    }

    return ,$failures
}

function Get-SimplifiedOpenAiFailureSeverity {
    param([string]$Message)

    $m = [string]$Message
    if ($m -match '(?i)^summary mots=|^summary title mots=|^summary tronque|body mots=\d+ (min=120|max=650)|title mots=|apostrophe FR|interpretive_role=|disclaimer legal manquant') {
        return "p1"
    }
    return "p0"
}

function Resolve-SimplifiedOpenAiModelFromCatalog {
    param(
        [string]$LlmBase,
        $Headers
    )

    try {
        $providers = Invoke-RestMethod -Method Get -Uri "$($LlmBase.TrimEnd('/'))/v1/providers" -Headers $Headers -TimeoutSec 10
        if ([string]$providers.default_provider -eq "openai" -and -not [string]::IsNullOrWhiteSpace([string]$providers.default_model)) {
            return [string]$providers.default_model
        }
        foreach ($row in @($providers.models)) {
            if ([string]$row.provider -eq "openai") {
                return [string]$row.model
            }
        }
    } catch {
        return $null
    }
    return $null
}

function New-SimplifiedOpenAiQualityMetrics {
    param(
        [string]$LlmBase,
        $Headers
    )

    return [ordered]@{
        generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
        provider         = "openai"
        model            = (Resolve-SimplifiedOpenAiModelFromCatalog -LlmBase $LlmBase -Headers $Headers)
        profile_code     = "natal_simplified"
        prompt_version   = "v1"
        cases            = @()
        p0_failures      = @()
        p1_failures      = @()
        p2_warnings      = @()
    }
}

function Add-SimplifiedOpenAiQualityCaseResult {
    param(
        $Metrics,
        [string]$Label,
        [string]$RunId,
        [bool]$Success,
        [string[]]$Failures,
        [string[]]$Warnings
    )

    $Metrics.cases += [ordered]@{
        label   = $Label
        run_id  = $RunId
        success = $Success
    }

    foreach ($f in @($Failures)) {
        $plain = if ($f -like "strict: *") { $f.Substring(8) } else { $f }
        $entry = [ordered]@{ case = $Label; message = $f }
        if ((Get-SimplifiedOpenAiFailureSeverity -Message $plain) -eq "p1") {
            $Metrics.p1_failures += $entry
        } else {
            $Metrics.p0_failures += $entry
        }
    }

    foreach ($w in @($Warnings)) {
        $Metrics.p2_warnings += [ordered]@{ case = $Label; message = $w }
    }
}

function Export-SimplifiedQualitySummary {
    param(
        $Metrics,
        [string]$OutputPath
    )

    $cases = @($Metrics.cases)
    $p0Details = @($Metrics.p0_failures)
    $p1Details = @($Metrics.p1_failures)
    $p2Warnings = @($Metrics.p2_warnings)
    $caseCount = $cases.Count
    $successCount = @($cases | Where-Object { $_.success }).Count
    $p0Count = $p0Details.Count
    $p1Count = $p1Details.Count
    $summary = [ordered]@{
        generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
        provider         = $Metrics.provider
        model            = $Metrics.model
        profile_code     = $Metrics.profile_code
        prompt_version   = $Metrics.prompt_version
        cases            = $caseCount
        success          = $successCount
        p0_failures      = $p0Count
        p1_failures      = $p1Count
        p2_warnings      = $p2Warnings
        gate_passed      = ($p0Count -eq 0 -and $p1Count -eq 0 -and $successCount -eq $caseCount -and $caseCount -gt 0)
        case_runs        = $cases
        p0_details       = $p0Details
        p1_details       = $p1Details
    }
    $summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $OutputPath -Encoding utf8
    return $summary
}

function Assert-SimplifiedStrictOpenAiQuality {
    param(
        $ApiResponse,
        $Content
    )

    $failures = [System.Collections.Generic.List[string]]::new()
    $warnings = [System.Collections.Generic.List[string]]::new()
    $allowedBasis = @($ApiResponse.calculation.llm_payload.allowed_astro_basis_fact_ids)
    $blockedFacts = @($ApiResponse.calculation.llm_payload.blocked_interpretation_fact_codes)

    foreach ($ch in @($Content.chapters)) {
        $bodyWords = Get-SimplifiedWordCount -Text $ch.body
        if ($bodyWords -lt 120) {
            $failures.Add("$($ch.code) body mots=$bodyWords min=120 (OpenAI)")
        } elseif ($bodyWords -lt 150) {
            $warnings.Add("$($ch.code) body mots=$bodyWords proche minimum OpenAI (P2)")
        }
        if ($bodyWords -gt 650) {
            $failures.Add("$($ch.code) body mots=$bodyWords max=650 (OpenAI)")
        } elseif ($bodyWords -gt 580) {
            $warnings.Add("$($ch.code) body mots=$bodyWords proche maximum OpenAI (P2)")
        }
        foreach ($basis in @($ch.astro_basis)) {
            if (-not $basis.fact_id) { continue }
            if ($allowedBasis -notcontains $basis.fact_id) {
                $failures.Add("astro_basis.fact_id hors whitelist: $($basis.fact_id)")
            }
            if ($basis.fact_id -match 'ascendant|house|sect') {
                $failures.Add("astro_basis interdit (asc/house/sect): $($basis.fact_id)")
            }
        }
        if ($ch.interpretive_role -and $ch.interpretive_role -notin @("core", "supporting", "nuance")) {
            $failures.Add("$($ch.code) interpretive_role=$($ch.interpretive_role)")
        }
    }

    if ($Content.summary) {
        $st = [string]$Content.summary.short_text
        if ($st -match '\.\.\.|…') {
            $failures.Add("summary tronque avec suspension")
        }
        $summaryWords = Get-SimplifiedWordCount -Text $st
        if ($summaryWords -gt 75) {
            $failures.Add("summary mots=$summaryWords max=75")
        } elseif ($summaryWords -gt 60) {
            $warnings.Add("summary mots=$summaryWords proche maximum OpenAI (P2)")
        }
        $titleWords = Get-SimplifiedWordCount -Text $Content.summary.title
        if ($titleWords -lt 1) {
            $failures.Add("summary title vide")
        }
        if ($titleWords -gt 14) {
            $failures.Add("summary title mots=$titleWords max=14")
        }
    }

    $allText = @()
    foreach ($ch in @($Content.chapters)) {
        $allText += $ch.body
        $allText += $ch.title
    }
    if ($Content.summary) {
        $allText += $Content.summary.short_text
        $allText += $Content.summary.title
    }
    if ($Content.legal -and $Content.legal.disclaimer) {
        $allText += $Content.legal.disclaimer
    }
    $joined = ($allText -join " ")

    if ($joined -match '\bl impression\b|\bd un\b|\bd une\b|\bl un\b|\bl une\b|\bqu il\b|\bqu elle\b|\bqu on\b') {
        $failures.Add("apostrophe FR cassee detectee")
    }

    $lower = $joined.ToLowerInvariant()
    $affirmativePatterns = @(
        'ascendant (en|est|du |de la |:)\s*(b[eé]lier|taureau|g[eé]meaux|cancer|lion|vierge|balance|scorpion|sagittaire|capricorne|verseau|poissons)',
        'votre ascendant (indique|montre|reveal|signifie)',
        'dans votre maison\s+\d',
        'maison\s+(1|2|3|4|5|6|7|8|9|10|11|12|i{1,3}|iv|v|vi|vii|viii|ix|x|xi|xii)\s',
        'maison\s+(i{1,3}|iv|v|vi|vii|viii|ix|x|xi|xii)\s+(montre|indique|signifie)'
    )
    foreach ($pat in $affirmativePatterns) {
        if ($lower -match $pat) {
            $failures.Add("interpretation affirmative interdite: $pat")
            break
        }
    }

    if ($blockedFacts -contains "sun.sign") {
        $codes = @($Content.chapters | ForEach-Object { $_.code })
        if ($codes -notcontains "ambiguous_core_identity") {
            $failures.Add("sun.sign bloque mais chapitre ambiguous_core_identity absent")
        }
        foreach ($ch in @($Content.chapters)) {
            if ($ch.code -eq "ambiguous_core_identity") {
                if ($ch.confidence -and $ch.confidence -ne "low") {
                    $failures.Add("ambiguous_core_identity confidence=$($ch.confidence)")
                }
                if ($ch.body -notmatch 'soleil|determin|certitude|changement|zone') {
                    $failures.Add("ambiguous_core_identity ne mentionne pas l incertitude solaire")
                }
                foreach ($basis in @($ch.astro_basis)) {
                    if ($basis.fact_id -in @("placement:sun", "placement:moon")) {
                        $failures.Add("ambiguous_core_identity basis interdit: $($basis.fact_id)")
                    }
                }
            }
        }
    }

    return [ordered]@{
        Failures = @($failures.ToArray())
        Warnings = @($warnings.ToArray())
    }
}

function Test-SimplifiedCatalogReady {
    param([string]$CalculatorBase, [hashtable]$Headers)
    $ready = Invoke-RestMethod -Method Get -Uri "$($CalculatorBase.TrimEnd('/'))/health/ready" -Headers $Headers
    if ($ready.status -ne "ready") { return "Calculateur non prêt." }
    return $null
}

function Test-LlmFakeProviderReady {
    param(
        [string]$LlmBase,
        [hashtable]$Headers
    )

    try {
        $providers = Invoke-RestMethod -Method Get -Uri "$($LlmBase.TrimEnd('/'))/v1/providers" -Headers $Headers -TimeoutSec 10
        $default = [string]$providers.default_provider
        if ($default -eq "fake") { return $null }
        $hasFakeModel = @($providers.models) | Where-Object { $_.provider -eq "fake" }
        if ($providers.fake_enabled -and $hasFakeModel.Count -gt 0 -and [string]::IsNullOrWhiteSpace($default)) {
            return $null
        }
        return @"
Le gateway LLM n'utilise pas le provider fake (default=$default).
Pour les tests E2E sans cout OpenAI :
  docker compose up -d --build astral_llm_api
  (docker-compose force ASTRAL_LLM_DEFAULT_PROVIDER=fake)
Ou lancez avec -UseReal si vous acceptez les appels OpenAI.
"@
    } catch {
        return "Impossible de lire /v1/providers sur $LlmBase"
    }
}

function Write-SimplifiedTestBanner {
    param(
        [string]$Title,
        [string]$CalculatorBase,
        [string]$LlmBase = ""
    )
    Write-Host ""
    Write-Host "=== $Title ===" -ForegroundColor Cyan
    Write-Host "Calculateur : $CalculatorBase"
    if ($LlmBase) { Write-Host "LLM         : $LlmBase" }
}

function Assert-SimplifiedOrchestrationRejected {
    param(
        $Result,
        $Case
    )

    $failures = [System.Collections.Generic.List[string]]::new()
    $expectedStatus = if ($Case.ExpectedOrchestrationStatus) { $Case.ExpectedOrchestrationStatus } else { 400 }

    if ($Result.StatusCode -ne $expectedStatus) {
        $failures.Add("HTTP $($Result.StatusCode) attendu $expectedStatus")
    }

    $body = $Result.Body
    if ($null -eq $body) {
        $failures.Add("corps JSON absent")
        return @($failures)
    }

    if ($body.calculation -or $body.reading -or $body.reading_completeness) {
        $failures.Add("enveloppe orchestrée interdite sur erreur entrée (calculation/reading/reading_completeness)")
    }

    if ($body.status -ne "failed") {
        $failures.Add("status attendu failed, recu $($body.status)")
    }

    if ($Case.ExpectedErrorCode) {
        $code = $body.error.code
        if ($code -ne $Case.ExpectedErrorCode) {
            $failures.Add("error.code=$code attendu $($Case.ExpectedErrorCode)")
        }
    }

    return @($failures)
}

function Write-SimplifiedCaseResult {
    param(
        [string]$Label,
        [bool]$Passed,
        [string[]]$Failures = @()
    )
    if ($Passed) {
        Write-Host "  [OK] $Label" -ForegroundColor Green
    } else {
        Write-Host "  [FAIL] $Label" -ForegroundColor Red
        foreach ($f in $Failures) {
            Write-Host "         - $f" -ForegroundColor Yellow
        }
    }
}
