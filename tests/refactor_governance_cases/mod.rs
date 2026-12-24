use super::*;
#[test]
fn simplified_and_horoscope_do_not_import_natal_internals() {
    let root = workspace_root().join("astral_calculator/src");
    for restricted_root in [
        root.join("features/simplified"),
        root.join("features/horoscope"),
    ] {
        for file in collect_rs_files(&restricted_root) {
            let content = read(&file);
            let legacy_natal_aspects = ["crate::", "natal::", "aspects"].join("");
            let legacy_natal_ephemeris = ["crate::", "natal::", "ephemeris"].join("");
            let natal_feature_internals = ["crate::", "features::", "natal::"].join("");
            assert!(
                !content.contains(&legacy_natal_aspects),
                "{} imports {}",
                file.display(),
                legacy_natal_aspects
            );
            assert!(
                !content.contains(&legacy_natal_ephemeris),
                "{} imports {}",
                file.display(),
                legacy_natal_ephemeris
            );
            assert!(
                !content.contains(&natal_feature_internals),
                "{} imports {} internals",
                file.display(),
                natal_feature_internals
            );
        }
    }
}

#[test]
fn application_layer_does_not_import_feature_modules() {
    let root = workspace_root().join("astral_calculator/src/application");
    for file in collect_rs_files(&root) {
        let content = read(&file);
        assert!(
            !content.contains("crate::features::"),
            "{} imports crate::features::*; application must depend on neutral domain/application records only",
            file.display()
        );
    }
}

#[test]
fn services_do_not_depend_on_reference_catalog_composite_trait() {
    let root = workspace_root().join("astral_calculator/src");
    for restricted_root in [
        root.join("engine/application"),
        root.join("features/horoscope/application"),
        root.join("features/simplified/application"),
        root.join("features/simplified/service.rs"),
    ] {
        if restricted_root.is_dir() {
            for file in collect_rs_files(&restricted_root) {
                let content = read(&file);
                assert!(
                    !content.contains("ReferenceCatalog"),
                    "{} still depends on broad ReferenceCatalog; use narrow ports instead",
                    file.display()
                );
            }
            continue;
        }

        let content = read(&restricted_root);
        assert!(
            !content.contains("ReferenceCatalog"),
            "{} still depends on broad ReferenceCatalog; use narrow ports instead",
            restricted_root.display()
        );
    }
}

#[test]
fn simplified_service_does_not_hard_code_reference_system_ids() {
    let path = workspace_root().join("astral_calculator/src/features/simplified/service.rs");
    let content = read(&path);
    for forbidden in [
        "zodiacal_reference_system_id: 1",
        "coordinate_reference_system_id: 1",
    ] {
        assert!(
            !content.contains(forbidden),
            "{} still contains hard-coded canonical id {}",
            path.display(),
            forbidden
        );
    }
}

#[test]
fn non_natal_feature_services_use_shared_transient_chart_seam() {
    let root = workspace_root().join("astral_calculator/src");
    let transient_chart = root.join("application/transient_chart.rs");
    assert!(
        transient_chart.exists(),
        "missing shared transient chart seam {}",
        transient_chart.display()
    );

    for relative in [
        "features/simplified/application/simplified_natal_service.rs",
        "features/horoscope/application/horoscope_service.rs",
        "features/horoscope/daily.rs",
    ] {
        let path = root.join(relative);
        let content = read(&path);
        assert!(
            !content.contains(".calculate_chart("),
            "{} bypasses shared geometry",
            path.display()
        );
    }
    let daily = read(&root.join("features/horoscope/daily.rs"));
    assert!(daily.contains("calculate_transient_sky_positions"));
    assert!(daily.contains("calculate_local_chart_facts"));
    let simplified =
        read(&root.join("features/simplified/application/simplified_natal_service.rs"));
    assert!(simplified.contains("collect_chart_sign_facts"));
    assert!(simplified.contains("collect_summary_sign_facts"));
}

#[test]
fn horoscope_builder_period_profiles_do_not_decode_included_days_json_in_builder() {
    let path = workspace_root().join("astral_calculator/src/features/horoscope/builders.rs");
    let content = read(&path);
    assert!(
        !content.contains("serde_json::from_value::<Vec<String>>"),
        "{} must consume typed included_days data from the application boundary instead of decoding raw JSON in the builder",
        path.display()
    );
}

#[test]
fn horoscope_repository_keeps_included_days_decode_contextualized_at_adapter_edge() {
    let repository =
        workspace_root().join("astral_calculator/src/infra/db/horoscope_repository.rs");
    let content = read(&repository);
    assert!(
        content.contains("fn decode_included_days("),
        "{} must keep an explicit adapter-edge decoder for included_days",
        repository.display()
    );
    assert!(
        content.contains("serde_json::from_value::<Vec<String>>"),
        "{} must decode SQL JSON included_days into typed day codes exactly at the repository edge",
        repository.display()
    );
    assert!(
        content.contains("RuntimeError::InvalidRuntimeTable")
            && content.contains("period_profile_code")
            && content.contains("included_days invalid"),
        "{} must contextualize invalid included_days rows with the period profile code",
        repository.display()
    );
}

#[test]
fn astrology_module_exists_and_feature_shared_is_not_used_for_astrology() {
    let root = workspace_root().join("astral_calculator/src");
    let astrology_mod = root.join("astrology/mod.rs");
    assert!(
        astrology_mod.exists(),
        "missing {}",
        astrology_mod.display()
    );

    for file in collect_rs_files(&root) {
        let content = read(&file);
        assert!(
            !content.contains("features/shared"),
            "{} references forbidden features/shared path",
            file.display()
        );
    }
}

#[test]
fn internal_code_uses_calculate_chart_instead_of_legacy_calculate_natal() {
    let root = workspace_root().join("astral_calculator/src");
    for file in collect_rs_files(&root) {
        let relative = file.strip_prefix(&root).expect("relative source path");
        if relative == Path::new("astrology").join("ephemeris.rs") {
            continue;
        }

        let content = read(&file);
        assert!(
            !content.contains(".calculate_natal("),
            "{} calls legacy EphemerisEngine::calculate_natal",
            file.display()
        );
    }
}

#[test]
fn astral_llm_worker_workspace_boundary_stays_explicit() {
    let root_manifest = workspace_root().join("Cargo.toml");
    let nested_manifest = workspace_root().join("astral_llm/Cargo.toml");
    let readme = workspace_root().join("astral_llm/README.md");
    let railguard = workspace_root().join("astral_llm/RAILGUARD.md");

    let root_manifest_content = read(&root_manifest);
    let nested_manifest_content = read(&nested_manifest);
    let readme_content = read(&readme);
    let railguard_content = read(&railguard);

    assert!(
        root_manifest_content.contains("\"astral_llm/crates/astral_llm_worker\""),
        "{} must keep astral_llm_worker in the parent workspace member list",
        root_manifest.display()
    );
    assert!(
        !nested_manifest_content.contains("\"crates/astral_llm_worker\""),
        "{} must not silently re-add astral_llm_worker without an explicit manifest/documentation slice",
        nested_manifest.display()
    );
    assert!(
        readme_content.contains("ne reference pas `astral_llm_worker`")
            && readme_content.contains("verifier depuis la racine du depot"),
        "{} must document that the nested workspace excludes astral_llm_worker and that verification happens from the repository root",
        readme.display()
    );
    assert!(
        railguard_content.contains("not a member of the nested")
            && railguard_content
                .contains("Parent-workspace commands are required for `astral_llm_worker`"),
        "{} must keep the worker boundary and parent-workspace verification rule explicit",
        railguard.display()
    );
}

#[test]
fn position_fact_json_shaping_lives_in_domain_chart_facts() {
    let root = workspace_root().join("astral_calculator/src");
    let ephemeris = read(&root.join("astrology/ephemeris.rs"));
    let chart_facts = read(&root.join("domain/chart_facts.rs"));

    for helper in [
        "calculated_position_facts_json",
        "angle_position_facts_json",
    ] {
        assert!(
            !ephemeris.contains(&format!("fn {helper}")),
            "astrology/ephemeris.rs must not own position facts_json shaping helper {helper}"
        );
    }

    for helper in [
        "facts_json_for_calculated_position",
        "facts_json_for_angle_position",
    ] {
        assert!(
            chart_facts.contains(&format!("fn {helper}")),
            "domain/chart_facts.rs must own typed position facts_json helper {helper}"
        );
    }
}
