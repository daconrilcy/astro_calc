use super::scores::ScoreSetup;
use super::support::{matrix, relocate};

#[tokio::test]
async fn lunar_sectors_use_unrounded_half_open_boundaries() {
    let scores = ScoreSetup::new().await;
    let case = matrix().remove(1);
    let codes = [
        "new_moon",
        "waxing_crescent",
        "first_quarter",
        "waxing_gibbous",
        "full_moon",
        "waning_gibbous",
        "last_quarter",
        "waning_crescent",
    ];
    for (index, expected) in codes.iter().enumerate() {
        let boundary = 22.5 + index as f64 * 45.0;
        for (angle, code) in [
            (boundary - 0.00000001, *expected),
            (boundary, codes[(index + 1) % 8]),
            (boundary + 0.00000001, codes[(index + 1) % 8]),
        ] {
            for profile in &scores.setup.profiles {
                let mut synthetic = scores.chart(&case, profile).await;
                for position in &mut synthetic.positions {
                    let longitude = match position.object_code.as_str() {
                        "sun" => 0.0,
                        "moon" => angle,
                        _ => continue,
                    };
                    relocate(position, longitude, &scores.setup, &synthetic.house_cusps);
                }
                super::support::refresh_aspects(&mut synthetic, &scores.setup, profile);
                let evidence = scores.evidence(&synthetic, profile).unwrap();
                assert_eq!(evidence.lunar_phase.phase_code, code, "angle {angle:.10}");
            }
        }
    }
}
