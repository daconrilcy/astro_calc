use std::collections::HashMap;

use astral_calculator::features::horoscope::{
    build_horoscope_daily_calculation_request_from_public,
    build_horoscope_period_calculation_request_from_public,
    HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE, HOROSCOPE_FREE_DAILY_SERVICE_CODE,
};
use serde_json::json;

use super::calculation_horoscope_instants::Setup;

#[tokio::test]
async fn daily_and_weekly_facts_are_complete_and_order_independent() {
    for school in ["traditional", "modern"] {
        let setup = Setup::new_for_profile(school).await;
        let offsets = HashMap::new();
        let daily = setup.daily().await;
        let facts = setup
            .context
            .calculate_daily_facts(&daily, &offsets)
            .await
            .unwrap();
        let slots: Vec<_> = facts
            .days
            .values()
            .flat_map(|day| day.values())
            .flat_map(|instant| instant.values())
            .collect();
        assert_eq!(slots.len(), 3);
        for (slot, hour) in slots.iter().zip([9, 15, 21]) {
            assert_eq!(
                slot.instant_utc.format("%H").to_string(),
                format!("{hour:02}")
            );
            assert_eq!(slot.positions.len(), 3);
            let moon = slot
                .positions
                .iter()
                .find(|p| p.position.object_code == "moon")
                .unwrap();
            assert_eq!(moon.natal_house_number, 12);
        }
        let reading = facts.project_daily(&daily, &offsets).unwrap();
        assert!(reading
            .slots
            .iter()
            .all(|slot| slot.moon_context["natal_house"] == 12));
        let mut reordered = daily.clone();
        reordered.slots.reverse();
        let other = setup
            .context
            .calculate_daily_facts(&reordered, &offsets)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&facts).unwrap(),
            serde_json::to_value(&other).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&reading).unwrap(),
            serde_json::to_value(other.project_daily(&reordered, &offsets).unwrap()).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&reading).unwrap(),
            serde_json::to_value(facts.project_daily(&reordered, &offsets).unwrap()).unwrap()
        );
        let mut wrong_profile = daily.clone();
        wrong_profile.slot_profile_code = Some("wrong".into());
        assert!(setup
            .context
            .calculate_daily_facts(&wrong_profile, &offsets)
            .await
            .is_err());
        let mut wrong_id = daily.clone();
        wrong_id.chart_calculation_id = "0".into();
        assert!(setup
            .context
            .calculate_daily_facts(&wrong_id, &offsets)
            .await
            .is_err());
        assert!(facts.project_daily(&wrong_id, &offsets).is_err());
        let mut wrong_service = daily.clone();
        wrong_service.service_code = HOROSCOPE_FREE_DAILY_SERVICE_CODE.into();
        assert!(facts.project_daily(&wrong_service, &offsets).is_err());
        let mut wrong_location = daily.clone();
        wrong_location.location = Some(astral_calculator::features::horoscope::HoroscopeLocation {
            latitude: -33.8688,
            longitude: 151.2093,
            label: None,
        });
        assert!(facts.project_daily(&wrong_location, &offsets).is_err());

        let free = build_horoscope_daily_calculation_request_from_public(
            &setup.catalog, HOROSCOPE_FREE_DAILY_SERVICE_CODE,
            &json!({"date":"2026-06-07","timezone":"UTC","chart_calculation_id":daily.chart_calculation_id}),
        ).await.unwrap();
        let free_facts = setup
            .context
            .calculate_daily_facts(&free, &offsets)
            .await
            .unwrap();
        let free_slot = free_facts
            .days
            .values()
            .flat_map(|d| d.values())
            .flat_map(|i| i.values())
            .next()
            .unwrap();
        assert_eq!(free_slot.instant_utc.format("%H").to_string(), "12");
        assert_eq!(
            free_slot
                .positions
                .iter()
                .find(|p| p.position.object_code == "moon")
                .unwrap()
                .natal_house_number,
            12
        );

        let week = build_horoscope_period_calculation_request_from_public(
            &setup.catalog, HOROSCOPE_BASIC_NEXT_7_DAYS_NATAL_SERVICE_CODE,
            &json!({"anchor_date":"2026-06-07","timezone":"Europe/Paris","chart_calculation_id":daily.chart_calculation_id}),
        ).await.unwrap();
        let week_facts = setup.context.calculate_period_facts(&week).await.unwrap();
        let instants: Vec<_> = week_facts
            .days
            .values()
            .flat_map(|d| d.values())
            .flat_map(|i| i.values())
            .collect();
        assert_eq!(instants.len(), 7);
        let signs: Vec<_> = instants
            .iter()
            .map(|instant| {
                assert_eq!(instant.instant_utc.format("%H").to_string(), "10");
                &*instant
                    .positions
                    .iter()
                    .find(|p| p.position.object_code == "moon")
                    .unwrap()
                    .position
                    .sign_code
            })
            .collect();
        assert_eq!(
            signs,
            ["pisces", "pisces", "aries", "aries", "aries", "taurus", "taurus"]
        );
        assert_eq!(
            instants
                .iter()
                .map(|i| i.natal_transits.len())
                .sum::<usize>(),
            25
        );
        assert_eq!(
            instants.iter().map(|i| i.sky_aspects.len()).sum::<usize>(),
            1
        );
        let first = instants[0];
        let moon = first
            .positions
            .iter()
            .find(|p| p.position.object_code == "moon")
            .unwrap();
        assert!((moon.position.longitude_deg - 334.855792).abs() < 0.00001);
        let mars = first
            .positions
            .iter()
            .find(|p| p.position.object_code == "mars")
            .unwrap();
        let uranus = first
            .natal_targets
            .iter()
            .find(|p| p.position.object_code == "uranus")
            .unwrap();
        assert_eq!(mars.natal_house_number, 1);
        assert_eq!(uranus.natal_house_number, 11);
        let square = first
            .natal_transits
            .iter()
            .find(|a| {
                a.source_id == mars.position.chart_object_id
                    && a.target_id == uranus.position.chart_object_id
                    && week_facts
                        .aspect_codes
                        .get(&a.aspect_id)
                        .is_some_and(|c| c == "square")
            })
            .unwrap();
        assert!((square.orb_deg - 0.312512).abs() < 0.00001);
        let projected = week_facts.project_period(&week).unwrap();
        assert_eq!(projected.snapshots.len(), 7);
        assert_eq!(projected.evidence_keys.len(), 25);
        for (snapshot, sign) in projected.snapshots.iter().zip(signs) {
            assert_eq!(snapshot.moon_context["moon_sign"], sign);
        }
        let projected_square = projected.snapshots[0]
            .transits_to_natal
            .iter()
            .find(|f| {
                f.transiting_object == "mars"
                    && f.natal_target.as_deref() == Some("natal_uranus")
                    && f.aspect.as_deref() == Some("square")
            })
            .unwrap();
        assert_eq!(projected_square.natal_house, Some(11));
        assert!(projected.snapshots[0]
            .natal_house_activations
            .iter()
            .any(|h| h["object"] == "mars" && h["house"] == 1));
        let mut reversed = week.clone();
        reversed.scan_plan.snapshots.reverse();
        reversed.period_resolution["included_dates"]
            .as_array_mut()
            .unwrap()
            .reverse();
        let reversed_facts = setup
            .context
            .calculate_period_facts(&reversed)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&week_facts).unwrap(),
            serde_json::to_value(&reversed_facts).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&projected).unwrap(),
            serde_json::to_value(reversed_facts.project_period(&reversed).unwrap()).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&projected).unwrap(),
            serde_json::to_value(week_facts.project_period(&reversed).unwrap()).unwrap()
        );
        let mut wrong_zone = week.clone();
        wrong_zone.period_resolution["timezone"] = json!("UTC");
        assert!(week_facts.project_period(&wrong_zone).is_err());

        let premium = setup.period().await;
        let premium_facts = setup
            .context
            .calculate_period_facts(&premium)
            .await
            .unwrap();
        let premium_instants: Vec<_> = premium_facts
            .days
            .values()
            .flat_map(|d| d.values())
            .flat_map(|i| i.values())
            .collect();
        assert_eq!(premium_instants.len(), 28);
        assert_eq!(
            premium_instants
                .iter()
                .map(|i| i.natal_transits.len())
                .sum::<usize>(),
            97
        );
        assert_eq!(
            premium_instants
                .iter()
                .map(|i| i.sky_aspects.len())
                .sum::<usize>(),
            3
        );
        let empty = premium_instants
            .iter()
            .filter(|i| i.natal_transits.is_empty() && i.sky_aspects.is_empty())
            .count();
        assert!(empty >= 3);
        let premium_reading = premium_facts.project_period(&premium).unwrap();
        assert_eq!(premium_reading.evidence_keys.len(), 97);
        for (instant, codes) in instants
            .iter()
            .map(|i| (*i, &week_facts.aspect_codes))
            .chain(
                premium_instants
                    .iter()
                    .map(|i| (*i, &premium_facts.aspect_codes)),
            )
        {
            for (aspects, targets) in [
                (&instant.sky_aspects, &instant.positions),
                (&instant.natal_transits, &instant.natal_targets),
            ] {
                for aspect in aspects {
                    let source = instant
                        .positions
                        .iter()
                        .find(|p| p.position.chart_object_id == aspect.source_id)
                        .unwrap();
                    let target = targets
                        .iter()
                        .find(|p| p.position.chart_object_id == aspect.target_id)
                        .unwrap();
                    let angle: f64 = match codes[&aspect.aspect_id].as_str() {
                        "conjunction" => 0.0,
                        "sextile" => 60.0,
                        "square" => 90.0,
                        "trine" => 120.0,
                        "opposition" => 180.0,
                        other => panic!("unexpected aspect {other}"),
                    };
                    let delta =
                        (source.position.longitude_deg - target.position.longitude_deg).abs();
                    let measured = (delta.min(360.0 - delta) - angle).abs();
                    assert!((measured - aspect.orb_deg).abs() < 1e-9);
                    assert!(measured <= aspect.limit_deg);
                }
            }
        }
    }
}
