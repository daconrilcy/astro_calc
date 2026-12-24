# Créer un thème et demander son horoscope

Ce parcours utilise les [jobs de calcul](integration_api_contract.md).
Il suppose une [installation locale prête](GUIDE_DEBUTANT_DOCKER.md),
une clé d'API LLM configurée, un worker relié au calculateur et un
fournisseur autorisé pour la cible. Pour une recette, sélectionner
le fournisseur factice avant de démarrer. Les deux demandes ci-dessous
peuvent lancer une génération de texte.

## Préparer l'identité

Dans PowerShell 7, charger la clé de la cible dans `ASTRAL_LLM_API_KEY`
sans la saisir dans un fichier versionné. L'exemple crée un secret
pour un seul demandeur et le conserve dans la session. En application,
le conserver dans le stockage sécurisé du demandeur jusqu'à la fin
des consultations et des calculs liés.

```powershell
$base = 'http://127.0.0.1:8081'
if (-not $env:ASTRAL_LLM_API_KEY) { throw 'Clé API manquante' }
$secret = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
$headers = @{
    'X-API-Key' = $env:ASTRAL_LLM_API_KEY
    'X-Tenant-Id' = 'recette-locale'
    'X-Window-Resume-Secret' = $secret
}
$services = Invoke-RestMethod "$base/v1/services" -Headers $headers
$services.services | Select-Object service_code, availability, supports_mercure
```

## Suivre une demande

Le serveur renvoie un identifiant dès l'acceptation. Le code ci-dessous
lit le statut à intervalles réguliers. La limite de cinq minutes porte
sur l'attente de l'exemple. Le calcul peut se poursuivre après ce délai.
Conserver alors le même identifiant et reprendre la consultation.

```powershell
function Wait-AstralCalculationJob {
    param([Parameter(Mandatory)][guid]$RunId)
    $end = [DateTime]::UtcNow.AddMinutes(5)
    do {
        $job = Invoke-RestMethod "$base/v1/jobs/$RunId" -Headers $headers
        if ($job.status -eq 'completed') { return $job.result }
        if ($job.status -notin @('queued', 'running')) {
            throw "Travail $RunId terminé avec l'état $($job.status) $($job.error.code)"
        }
        if ($job.progress) {
            Write-Host "$($job.progress.cursor) / $($job.progress.total)"
        }
        Start-Sleep -Milliseconds ([Math]::Max(250, [int]$job.poll_after_ms))
    } while ([DateTime]::UtcNow -lt $end)
    throw "Attente interrompue. Reprendre avec Wait-AstralCalculationJob -RunId $RunId"
}

function Submit-AstralCalculationJob {
    param([Parameter(Mandatory)]$Body, [Parameter(Mandatory)][guid]$Key)
    $submission = $headers.Clone()
    $submission['Idempotency-Key'] = $Key.ToString('N')
    $json = $Body | ConvertTo-Json -Depth 64 -Compress
    Invoke-RestMethod "$base/v1/jobs" -Method Post -Headers $submission `
        -ContentType 'application/json; charset=utf-8' -Body $json
}
```

## Créer un thème exact

Partir du contrat en service. L'exemple fourni utilise une naissance
synthétique. Choisir l'école avant la première soumission. Pour essayer
l'autre école, recommencer avec une nouvelle clé d'idempotence.

```powershell
$natal = (Invoke-RestMethod "$base/v1/services/natal_basic/contract" -Headers $headers).example_request
$natal.payload.request.selection.astrology_profile = 'traditional'
$natalKey = [guid]::NewGuid()
$accepted = Submit-AstralCalculationJob -Body $natal -Key $natalKey
$result = Wait-AstralCalculationJob -RunId $accepted.run_id
$chart = $result.calculation.calculation_result.chart_calculation_id
if (-not $chart) { throw 'Un thème natal exact est requis pour cet horoscope' }
```

Si la connexion est interrompue pendant la soumission, rejouer uniquement
la ligne de soumission avec la même valeur de `$natalKey`, le même corps
et les mêmes en-têtes. Un changement de données sur cette clé rend 409.
Une fenêtre terminée peut fournir le calcul avec
`reading_status = unavailable`. Présenter ses variations à l'utilisateur.

## Calculer l'horoscope du même demandeur

Le numéro de thème provient du résultat précédent. Le secret et les
autres droits restent identiques. Une nouvelle clé identifie l'opération
d'horoscope. La sélection du texte fait partie de la lecture, les faits
complets restent consultables sous `calculation.facts`.

```powershell
$daily = (Invoke-RestMethod "$base/v1/services/horoscope_free_daily/contract" -Headers $headers).example_request
$daily.payload.chart_calculation_id = [string]$chart
$daily.payload.astrology_profile = $natal.payload.request.selection.astrology_profile
$daily.payload.reference_version_id = $natal.payload.request.selection.reference_version_id
$dailyKey = [guid]::NewGuid()
$dailyAccepted = Submit-AstralCalculationJob -Body $daily -Key $dailyKey
$dailyResult = Wait-AstralCalculationJob -RunId $dailyAccepted.run_id
$dailyResult.reading_status
```

Pour changer de service, lire son propre `example_request`. Le Premium
local demande aussi le lieu d'observation et le système de maisons.
Pour une période, vérifier la date de départ et le fuseau. L'horoscope
doit référencer un thème issu du même parcours d'intégration.

## Diagnostiquer un refus

- **401 ou 404 à la lecture**. Vérifier la clé technique, le locataire,
  le secret et la durée de conservation. Ne jamais journaliser ces secrets.
- **422 à la soumission**. Relire le contrat publié et contrôler la
  version de l'enveloppe, celle de la demande et les champs obligatoires.
- **Échec après acceptation**. Lire `error.code` dans le statut. Vérifier
  l'école, la version de référence et le propriétaire du thème.
- **Fenêtre à recommencer**. Pour `WINDOW_EXPIRED`, `WINDOW_NOT_FOUND`
  ou `WINDOW_VERSION_CHANGED`, soumettre un nouveau job avec une nouvelle
  clé d'idempotence. Conserver cette clé lors des reprises du nouveau job.
- **Attente sans notification**. Les jobs de calcul désactivent Mercure.
  Consulter le statut en respectant `poll_after_ms`.

La [passerelle](../contracts/README.md) propose également les lectures
natales et les horoscopes. Elle utilise ses propres contrats d'entrée
et sa propre portée de demandeur.
