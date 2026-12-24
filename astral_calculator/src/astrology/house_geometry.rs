//! Géométrie des maisons astrologiques calculée à partir de faits métier.

use crate::astrology::angles::{arc_contains, normalize_degrees};
use crate::domain::HouseCuspFact;

/// Vérifie une partition orientée complète, dans l'ordre des maisons.
pub fn valid_house_partition(cusps: &[HouseCuspFact]) -> bool {
    if cusps.len() != 12
        || cusps.iter().enumerate().any(|(index, cusp)| {
            cusp.house_number != index as i32 + 1
                || !cusp.longitude_deg.is_finite()
                || !(0.0..360.0).contains(&cusp.longitude_deg)
        })
    {
        return false;
    }
    let mut total = 0.0;
    for index in 0..12 {
        let start = cusps[index].longitude_deg;
        let end = cusps[(index + 1) % 12].longitude_deg;
        let width = (end - start).rem_euclid(360.0);
        if width == 0.0 {
            return false;
        }
        total += width;
    }
    (total - 360.0).abs() < 1e-8
}

/// Localise une longitude dans l'arc demi-ouvert de sa cuspide.
pub fn house_number_from_cusps(longitude_deg: f64, cusps: &[HouseCuspFact]) -> Option<i32> {
    if !longitude_deg.is_finite() || !valid_house_partition(cusps) {
        return None;
    }
    let longitude = normalize_degrees(longitude_deg);
    (0..12).find_map(|index| {
        let start = cusps[index].longitude_deg;
        let end = cusps[(index + 1) % 12].longitude_deg;
        arc_contains(start, end, longitude).then_some(cusps[index].house_number)
    })
}
