use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};

/// Millisecondes depuis le 1er janvier 1970 (UTC).
pub type Millis = i64;

pub fn now_ms() -> Millis {
    Utc::now().timestamp_millis()
}

/// Début (inclus) et fin (exclue) du jour local qui contient `at`.
pub fn local_day_bounds(at: Millis) -> (Millis, Millis) {
    day_bounds_in(at, &Local)
}

/// Comme [`local_day_bounds`], pour n'importe quel fuseau (utile pour les tests).
pub fn day_bounds_in<Tz: TimeZone>(at: Millis, tz: &Tz) -> (Millis, Millis) {
    date_bounds_in(date_in(at, tz), tz)
}

/// Jour (date du calendrier) qui contient `at` dans le fuseau `tz`.
pub fn date_in<Tz: TimeZone>(at: Millis, tz: &Tz) -> NaiveDate {
    DateTime::<Utc>::from_timestamp_millis(at)
        .unwrap_or_default()
        .with_timezone(tz)
        .date_naive()
}

/// Début (inclus) et fin (exclue) d'un jour du calendrier dans le fuseau `tz`.
pub fn date_bounds_in<Tz: TimeZone>(date: NaiveDate, tz: &Tz) -> (Millis, Millis) {
    let next = date.succ_opt().unwrap_or(date);
    (midnight(date, tz), midnight(next, tz))
}

/// Clé d'un jour, au format "2026-11-06" (aussi utilisée par l'interface).
pub fn day_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn parse_day_key(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

/// Minuit local d'un jour. Gère les fuseaux où minuit n'existe pas
/// (passage à l'heure d'été à 0 h) en prenant la première heure valide.
fn midnight<Tz: TimeZone>(date: NaiveDate, tz: &Tz) -> Millis {
    let start = date.and_hms_opt(0, 0, 0).unwrap_or_default();
    (0..=3)
        .find_map(|hours| {
            tz.from_local_datetime(&(start + chrono::Duration::hours(hours)))
                .earliest()
        })
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| start.and_utc().timestamp_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn day_bounds_follow_the_time_zone() {
        // 6 nov. 2026, 23 h 30 UTC = 7 nov., 0 h 30 à Paris (UTC+1)
        let at = Utc.with_ymd_and_hms(2026, 11, 6, 23, 30, 0).unwrap().timestamp_millis();
        let paris = FixedOffset::east_opt(3600).unwrap();
        let (start, end) = day_bounds_in(at, &paris);
        let expected_start = Utc.with_ymd_and_hms(2026, 11, 6, 23, 0, 0).unwrap().timestamp_millis();
        assert_eq!(start, expected_start);
        assert_eq!(end - start, 24 * 3_600_000);
        assert!(start <= at && at < end);
    }
}
