//! Küçük yardımcılar: tarih biçimleme (bağımlılıksız), JSON okuma.

use serde_json::Value;

/// Unix saniyesi → "YYYY-AA-GG" (UTC). Howard Hinnant'ın civil-from-days algoritması.
pub fn fmt_unix(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn fmt_millis(ms: i64) -> String {
    fmt_unix(ms / 1000)
}

/// RFC 3339 ("2020-01-02T03:04:05Z") → "2020-01-02"; tanınmazsa olduğu gibi.
pub fn date_part(s: &str) -> String {
    s.split('T').next().unwrap_or(s).to_string()
}

/// Boş olmayan metin alanı.
pub fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// "Etiket: değer" parçalarını " | " ile birleştirir; boş değerleri atlar.
pub fn join_parts(parts: Vec<(&str, Option<String>)>) -> String {
    parts
        .into_iter()
        .filter_map(|(k, v)| v.filter(|s| !s.trim().is_empty()).map(|v| format!("{k}: {v}")))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Uzun metni tek satıra sıkıştırıp kısaltır.
pub fn clip(s: &str, max: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max {
        one
    } else {
        let mut t: String = one.chars().take(max).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_dates() {
        assert_eq!(fmt_unix(0), "1970-01-01");
        assert_eq!(fmt_unix(951_782_400), "2000-02-29"); // artık gün
        assert_eq!(fmt_unix(1_160_418_111), "2006-10-09"); // HN: pg
        assert_eq!(fmt_millis(1_700_000_000_000), "2023-11-14");
        assert_eq!(fmt_unix(-86_400), "1969-12-31");
    }

    #[test]
    fn helpers() {
        assert_eq!(date_part("2020-01-02T03:04:05Z"), "2020-01-02");
        assert_eq!(join_parts(vec![("a", Some("1".into())), ("b", None), ("c", Some(" ".into()))]), "a: 1");
        assert_eq!(clip("a   b\nc", 10), "a b c");
        assert_eq!(clip("abcdef", 3), "abc…");
    }
}
