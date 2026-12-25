use serde_json::{json, Value};

pub fn enrich(response: &mut Value) {
    let additions = [
        "Commencez par regarder ce qui mérite votre attention aujourd'hui. Une tâche familière peut servir de point de départ. Prenez le temps de retrouver les informations utiles avant de modifier votre organisation. Si une demande arrive au dernier moment, vérifiez votre disponibilité et proposez un délai réaliste.",
        "Un échange peut vous aider à mieux distinguer vos besoins de ceux de votre entourage. Posez une question précise et laissez votre interlocuteur terminer sa réponse. Vous pourrez ensuite décider ensemble du prochain geste utile, en gardant une marge pour ce qui reste encore incertain.",
        "Gardez une place pour les ajustements dans votre emploi du temps. Si une idée vous paraît séduisante, essayez de la traduire en une action simple. Vérifiez ce qui fonctionne avant de multiplier les engagements. Cette manière de procéder permet de conserver un rythme qui vous convient.",
        "Une décision pratique gagne à être examinée sous plusieurs angles. Notez les éléments déjà établis et ceux qui nécessitent une vérification. Dans une discussion délicate, revenez aux faits observables et proposez une formulation qui laisse à chacun la possibilité de préciser son point de vue.",
        "Revoyez les priorités que vous aviez choisies en début de semaine. Certaines peuvent rester inchangées tandis que d'autres demandent une nouvelle répartition du temps. Préférez un ajustement précis à une réorganisation complète. Une pause avant de répondre peut vous aider à retrouver la bonne mesure.",
        "Les échanges réguliers peuvent révéler une manière plus simple de coopérer. Demandez ce qui serait utile à l'autre personne et indiquez clairement ce que vous pouvez offrir. Un accord modeste, accompagné d'un moment prévu pour en reparler, donne un cadre concret à la suite.",
        "Prenez un moment pour observer les résultats de vos choix récents. Identifiez une habitude qui vous a soutenu et une autre qui a demandé trop d'efforts. Préparez la semaine suivante avec quelques repères faciles à adapter, en laissant de la place aux imprévus.",
    ];
    for (day, addition) in response["daily_timeline"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(additions)
    {
        let text = day["text"].as_str().unwrap();
        day["text"] = json!(format!("{text} {addition}"));
    }
    let domains = [
        "Dans les relations, une demande formulée clairement laisse à chacun le temps de réfléchir. Si les attentes diffèrent, cherchez un point d'accord limité et vérifiez ensuite si cet arrangement convient aux deux personnes.",
        "Pour les activités quotidiennes, distinguez les tâches urgentes de celles qui peuvent attendre. Un ordre de travail réaliste préserve votre attention et permet de terminer les engagements pris sans ajouter de pression inutile.",
        "Sur le plan des décisions personnelles, prenez appui sur des observations répétées. Évitez de tirer une conclusion définitive d'un seul échange. Gardez une trace des questions qui restent ouvertes pour pouvoir y revenir calmement.",
        "Lorsque vous partagez une responsabilité, précisez ce que chacun peut prendre en charge. Un point de suivi simple permet de corriger les malentendus et de répartir les efforts selon les disponibilités réelles.",
    ];
    for (section, addition) in response["domain_sections"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(domains)
    {
        let text = section["text"].as_str().unwrap();
        section["text"] = json!(format!("{text} {addition}"));
    }
}
