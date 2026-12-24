use crate::astrology::angles::normalize_degrees;

/// Distance à la frontière zodiacale la plus proche.
pub fn distance_to_sign_boundary_deg(longitude_deg: f64) -> f64 {
    let within_sign = normalize_degrees(longitude_deg) % 30.0;
    within_sign.min(30.0 - within_sign)
}
