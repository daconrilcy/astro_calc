use super::Database;
use astral_calculator::application::calculation_references::load_calculation_profile;
use astral_calculator::astrology::profile::{resolve_orb, OrbReason, ProfileContext, RuleRank};
use astral_calculator::domain::{
    CalculationProfileSnapshot, ProfileBodyClass, ProfileEndpoint, ProfileOrbRule,
};
use astral_calculator::infra::db::reference_repository::ReferenceRepository;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::str::FromStr;

fn assert_rejected_change(db: &Database, change: &str) {
    let query =
        format!("BEGIN; {change}; SELECT astral_calculation_publication_valid(900001); ROLLBACK;");
    assert_eq!(db.sql(&query), "f", "Invalid draft accepted after {change}");
    db.rejects(&format!(
        "BEGIN; {change}; UPDATE astral_reference_versions
         SET status = 'published', is_locked = true WHERE id = 900001; COMMIT;"
    ));
    assert_eq!(
        db.sql("SELECT status || '|' || is_locked::text FROM astral_reference_versions WHERE id = 900001"),
        "draft|false"
    );
}

pub(super) fn assert_invalid_typed_drafts(db: &Database) {
    let score_changes = [
        ("accidental_parameters,id", "1.5"),
        ("accidental_parameters,id", "1.0"),
        ("accidental_parameters,code", "null"),
        ("dominance_weights,0,min_value", "false"),
        ("dominance_weights,0,max_value", "1e500"),
        (
            "essential_weights,0,essential_dignity_types_id",
            "2147483648",
        ),
        ("essential_weights,0,score_value", "1e500"),
        ("essential_weights,0,functional_weight", "1e-500"),
        ("accidental_weights,0,score_profile_id", "1.0"),
        ("dominance_weights,0,factor_code", "null"),
        ("dominance_weights,0,normalization_method", "false"),
    ];
    for (path, value) in score_changes {
        assert_rejected_change(
            db,
            &format!(
                "UPDATE astral_calculation_profiles SET score_parameters =
             jsonb_set(score_parameters, '{{{path}}}', '{value}'::jsonb)
             WHERE reference_version_id = 900001 AND code = 'traditional'"
            ),
        );
    }
    let changes = [
        "UPDATE astral_calculation_profiles SET station_deg_per_day = 'NaN'::numeric
         WHERE reference_version_id = 900001 AND code = 'traditional'",
        "UPDATE astral_calculation_profiles SET station_deg_per_day = 'Infinity'::numeric
         WHERE reference_version_id = 900001 AND code = 'traditional'",
        "UPDATE astral_calculation_profiles SET phase_exact_deg = 1e-500
         WHERE reference_version_id = 900001 AND code = 'traditional'",
        "UPDATE astral_calculation_profiles SET intensity_thresholds =
         jsonb_set(intensity_thresholds, '{strong_ratio}', '1e-500')
         WHERE reference_version_id = 900001 AND code = 'traditional'",
        "UPDATE astral_calculation_profiles SET intensity_thresholds =
         jsonb_set(intensity_thresholds, '{strong_ratio}', '0.6599999999999999999999999')
         WHERE reference_version_id = 900001 AND code = 'traditional'",
        "UPDATE astral_aspect_definitions SET default_orb_deg = 'NaN'::numeric
         WHERE reference_version_id = 900001 AND astral_system_id = 1 AND is_major AND aspect_id = 1",
        "UPDATE astral_object_sign_dignities SET weight = NULL
         WHERE reference_version_id = 900001 AND astral_system_id = 1 AND is_primary AND astral_dignity_type_id = 1",
        "UPDATE astral_aspect_orb_rules SET orb_deg = 'Infinity'::numeric
         WHERE id = (SELECT min(id) FROM astral_aspect_orb_rules WHERE reference_version_id = 900001)",
        "UPDATE astral_aspect_orb_rules SET source_body_type = NULL
         WHERE id = (SELECT min(id) FROM astral_aspect_orb_rules WHERE reference_version_id = 900001)",
        "UPDATE astral_aspect_orb_rules SET calculation_context = 'progression_to_natal'
         WHERE id = (SELECT min(id) FROM astral_aspect_orb_rules WHERE reference_version_id = 900001)",
    ];
    for change in changes {
        assert_rejected_change(db, change);
    }
    let nullable = "BEGIN; UPDATE astral_calculation_profiles SET score_parameters =
        jsonb_set(score_parameters, '{dominance_weights,0,min_value}', 'null')
        WHERE reference_version_id = 900001 AND code = 'traditional';
        SELECT astral_calculation_publication_valid(900001); ROLLBACK;";
    assert_eq!(db.sql(nullable), "t");
}

pub(super) fn assert_divergent_profiles(db: &Database) {
    let rule = "reference_version_id = 900001 AND astral_system_id = 2
        AND aspect_id = 1 AND calculation_context = 'natal'
        AND source_body_type = 'luminary' AND target_body_type = 'any'
        AND source_chart_object_id IS NULL AND target_chart_object_id IS NULL
        AND source_astral_point_id IS NULL AND target_astral_point_id IS NULL
        AND source_angle_point_id IS NULL AND target_angle_point_id IS NULL AND is_enabled";
    assert_eq!(
        db.sql(&format!(
            "SELECT count(*) FROM astral_aspect_orb_rules WHERE {rule}"
        )),
        "1"
    );
    db.sql(&format!(
        "UPDATE astral_aspect_orb_rules SET orb_deg = 7 WHERE {rule}"
    ));
    assert_rejected_change(
        db,
        r#"UPDATE astral_calculation_profiles SET intensity_thresholds = intensity_thresholds ||
        '{"strong_ratio":0.65999999999999808,"moderate_ratio":0.659999999999998081}'::jsonb
        WHERE reference_version_id = 900001 AND code = 'traditional'"#,
    );
    db.sql(
        r#"UPDATE astral_calculation_profiles SET intensity_thresholds = intensity_thresholds ||
        '{"strong_ratio":0.65999999999999808,"moderate_ratio":0.65999999999999809}'::jsonb
        WHERE reference_version_id = 900001 AND code = 'traditional'"#,
    );
    db.sql(
        "UPDATE astral_reference_versions SET status = 'published', is_locked = true
        WHERE id = 900001",
    );
    let port: u16 = std::env::var("ASTRAL_CALCULATION_BOOTSTRAP_PORT")
        .expect("set ASTRAL_CALCULATION_BOOTSTRAP_PORT")
        .parse()
        .expect("valid host port");
    let url = std::env::var("DATABASE_URL").expect("set DATABASE_URL to isolated V05 database");
    let options = PgConnectOptions::from_str(&url)
        .expect("valid PostgreSQL connection options")
        .host("127.0.0.1")
        .port(port)
        .username("postgres")
        .database(&db.name);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("create test runtime");
    runtime.block_on(async {
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect_with(options)
            .await
            .unwrap();
        let repo = ReferenceRepository::new(pool.clone());
        for (version, code, limit, includes) in [
            (900001, "traditional", 10.0, true),
            (900001, "modern", 7.0, false),
            (2, "modern", 10.0, true),
        ] {
            let profile = load_calculation_profile(&repo, version, code)
                .await
                .unwrap();
            let conjunction = profile
                .aspects
                .iter()
                .find(|a| a.code == "conjunction")
                .unwrap();
            let decision =
                resolve_orb(&profile, ProfileContext::Natal, conjunction.aspect_id, 1, 3).unwrap();
            assert_eq!(decision.reference_version_id, version);
            assert_eq!(decision.profile_code, code);
            assert!(decision.selected_rule_id.is_some());
            assert_eq!(decision.limit_deg, limit);
            assert_eq!(decision.contains(8.4796), includes);
            if version == 900001 && code == "traditional" {
                assert_decoded_thresholds(&profile);
                assert_ranked_rules(&profile, conjunction.aspect_id);
            }
        }
        pool.close().await;
    });
}

fn assert_decoded_thresholds(profile: &CalculationProfileSnapshot) {
    let thresholds = &profile.profile.intensity_thresholds;
    assert_eq!(thresholds.strong_ratio.to_bits(), 0x3fe5_1eb8_51eb_850d);
    assert_eq!(thresholds.moderate_ratio.to_bits(), 0x3fe5_1eb8_51eb_850e);
    assert!(thresholds.strong_ratio < thresholds.moderate_ratio);
    assert!(thresholds.moderate_ratio < thresholds.weak_ratio);
}

fn endpoint(class: ProfileBodyClass, object: Option<i32>) -> ProfileEndpoint {
    ProfileEndpoint {
        body_type: class,
        chart_object_id: object,
        astral_point_id: None,
        angle_point_id: None,
    }
}

fn rule(
    id: i32,
    aspect_id: i32,
    context: &str,
    priority: i32,
    source: ProfileEndpoint,
    target: ProfileEndpoint,
) -> ProfileOrbRule {
    ProfileOrbRule {
        id,
        aspect_id,
        calculation_context: context.to_owned(),
        source,
        target,
        orb_deg: if id == -1 { 7.0 } else { 9.0 },
        priority,
    }
}

fn assert_winner(
    base: &CalculationProfileSnapshot,
    aspect: i32,
    context: ProfileContext,
    rules: Vec<ProfileOrbRule>,
    winner: i32,
    rank: RuleRank,
) {
    let mut profile = base.clone();
    profile.rules = rules;
    let decision = resolve_orb(&profile, context, aspect, 1, 3).unwrap();
    assert_eq!(decision.reason, OrbReason::RankedRule);
    assert_eq!(decision.selected_rule_id, Some(winner));
    assert_eq!(decision.fallback_definition_id, None);
    assert_eq!(decision.limit_deg, 7.0);
    assert_eq!(decision.candidates[0].rank, rank);
    profile.rules.reverse();
    assert_eq!(
        resolve_orb(&profile, context, aspect, 1, 3).unwrap(),
        decision
    );
}

fn assert_ranked_rules(base: &CalculationProfileSnapshot, aspect: i32) {
    use ProfileBodyClass::{Any, Luminary, PersonalPlanet};
    use ProfileContext::{Natal, SkyToSky, TransitToNatal};
    let any = || endpoint(Any, None);
    let sun = || endpoint(Luminary, Some(1));
    let luminary = || endpoint(Luminary, None);
    let personal = || endpoint(PersonalPlanet, None);

    // Context outranks priority and specificity.
    assert_winner(
        base,
        aspect,
        Natal,
        vec![
            rule(-1, aspect, "natal", 1, any(), any()),
            rule(-2, aspect, "any", 999, sun(), personal()),
        ],
        -1,
        RuleRank(true, 1, 0, 0),
    );
    // Priority outranks an explicit identifier.
    assert_winner(
        base,
        aspect,
        Natal,
        vec![
            rule(-1, aspect, "natal", 2, any(), any()),
            rule(-2, aspect, "natal", 1, sun(), personal()),
        ],
        -1,
        RuleRank(true, 2, 0, 0),
    );
    // An identifier outranks a class-only match.
    assert_winner(
        base,
        aspect,
        Natal,
        vec![
            rule(-1, aspect, "natal", 1, sun(), any()),
            rule(-2, aspect, "natal", 1, luminary(), personal()),
        ],
        -1,
        RuleRank(true, 1, 1, 1),
    );
    // A class outranks an unrestricted endpoint.
    assert_winner(
        base,
        aspect,
        Natal,
        vec![
            rule(-1, aspect, "natal", 1, luminary(), any()),
            rule(-2, aspect, "natal", 1, any(), any()),
        ],
        -1,
        RuleRank(true, 1, 0, 1),
    );

    let mut profile = base.clone();
    profile.rules = vec![rule(-1, aspect, "sky_to_sky", 1, personal(), luminary())];
    let sky = resolve_orb(&profile, SkyToSky, aspect, 1, 3).unwrap();
    assert!(sky.candidates[0].reversed);
    assert_eq!(sky.selected_rule_id, Some(-1));
    profile.rules[0].calculation_context = "transit_to_natal".into();
    assert!(resolve_orb(&profile, TransitToNatal, aspect, 1, 3).is_err());
    let transit = resolve_orb(&profile, TransitToNatal, aspect, 3, 1).unwrap();
    assert!(!transit.candidates[0].reversed);
    assert_eq!(transit.selected_rule_id, Some(-1));
    profile.rules.push(rule(
        -2,
        aspect,
        "transit_to_natal",
        1,
        personal(),
        luminary(),
    ));
    assert!(resolve_orb(&profile, TransitToNatal, aspect, 3, 1).is_err());
    profile.rules.reverse();
    assert!(resolve_orb(&profile, TransitToNatal, aspect, 3, 1).is_err());

    let (&angle_id, &object_id) = base.angle_objects.iter().next().unwrap();
    let other = *base
        .angle_objects
        .values()
        .find(|&&id| id != object_id)
        .unwrap();
    let mut angle = endpoint(ProfileBodyClass::Angle, None);
    angle.angle_point_id = Some(angle_id);
    profile.rules = vec![rule(-1, aspect, "transit_to_natal", 1, angle, any())];
    let matched = resolve_orb(&profile, TransitToNatal, aspect, object_id, 1).unwrap();
    assert_eq!(matched.candidates[0].rank, RuleRank(true, 1, 1, 1));
    assert_eq!(matched.selected_rule_id, Some(-1));
    assert!(resolve_orb(&profile, TransitToNatal, aspect, other, 1).is_err());
}
