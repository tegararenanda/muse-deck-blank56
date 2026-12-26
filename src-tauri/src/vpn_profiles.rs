//! Pure helpers for organising imported VPN profiles: which country a
//! profile exits in, which server to try next, and what to call a
//! profile imported from a file.
//!
//! The route stays global for the whole app. Countries only help the
//! user pick one of their own profiles, and bound automatic failover:
//! it must never move the exit to a country the user did not choose.

use crate::isolation::detect_place;
use crate::store::VpnProfileMeta;

/// Same ceiling `backup::validate_payload` enforces: importing more
/// would produce a backup this app then refuses to restore.
pub const MAX_PROFILES: usize = 200;
pub const MAX_BATCH_FILES: usize = 50;

/// ISO 3166-1 alpha-2 country a profile exits in, or None when its
/// name/endpoint does not say. Built on `detect_place`, so the picker
/// can never disagree with the timezone privacy isolation presents.
pub fn country_code(profile: &VpnProfileMeta) -> Option<&'static str> {
    timezone_country(detect_place(profile)?.timezone)
}

fn timezone_country(timezone: &str) -> Option<&'static str> {
    Some(match timezone {
        "Asia/Singapore" => "SG",
        "Australia/Sydney" | "Australia/Melbourne" | "Australia/Perth" | "Australia/Brisbane" => {
            "AU"
        }
        "Pacific/Auckland" => "NZ",
        "Asia/Tokyo" => "JP",
        "Asia/Seoul" => "KR",
        "Asia/Hong_Kong" => "HK",
        "Asia/Taipei" => "TW",
        "Asia/Kuala_Lumpur" => "MY",
        "Asia/Jakarta" => "ID",
        "Asia/Bangkok" => "TH",
        "Asia/Manila" => "PH",
        "Asia/Ho_Chi_Minh" => "VN",
        "Asia/Kolkata" => "IN",
        "Asia/Dubai" => "AE",
        "Europe/London" => "GB",
        "Europe/Dublin" => "IE",
        "Europe/Paris" => "FR",
        "Europe/Berlin" => "DE",
        "Europe/Amsterdam" => "NL",
        "Europe/Bucharest" => "RO",
        "Europe/Warsaw" => "PL",
        "Europe/Oslo" => "NO",
        "America/Mexico_City" => "MX",
        "Europe/Zurich" => "CH",
        "Europe/Stockholm" => "SE",
        "Europe/Madrid" => "ES",
        "Europe/Rome" => "IT",
        "America/New_York" | "America/Chicago" | "America/Denver" | "America/Los_Angeles" => "US",
        "America/Toronto" => "CA",
        "America/Sao_Paulo" => "BR",
        "Africa/Johannesburg" => "ZA",
        _ => return None,
    })
}

/// Next server in the same country as `current_id`, round-robin from
/// it, leaving out profiles `skip` rejects. None when that country has
/// no other server, or when the current country is unknown: two
/// unknown profiles may well be in different countries.
pub fn next_server<'a>(
    profiles: &'a [VpnProfileMeta],
    current_id: &str,
    skip: impl Fn(&VpnProfileMeta) -> bool,
) -> Option<&'a VpnProfileMeta> {
    let start = profiles.iter().position(|p| p.id == current_id)?;
    let country = country_code(&profiles[start])?;
    (1..profiles.len())
        .map(|step| &profiles[(start + step) % profiles.len()])
        .find(|p| country_code(p) == Some(country) && !skip(p))
}

/// Profile name for an imported file: its name without the extension.
/// Accepts both separators so the result does not depend on the OS.
pub fn name_from_path(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let stem = match file.rsplit_once('.') {
        Some((stem, ext))
            if ext.eq_ignore_ascii_case("conf") || ext.eq_ignore_ascii_case("txt") =>
        {
            stem
        }
        _ => file,
    };
    crate::wgconf::sanitize_name(stem, "VPN profile")
}

/// `name`, or `name (2)`, `name (3)`… when another profile already
/// uses it, so two servers are never indistinguishable in the list.
pub fn unique_name(profiles: &[VpnProfileMeta], name: &str) -> String {
    let taken = |candidate: &str| profiles.iter().any(|p| p.name == candidate);
    if !taken(name) {
        return name.to_string();
    }
    // Leave room for the suffix inside sanitize_name's 40 characters,
    // or it would be cut off again and the names collide.
    let base: String = name.chars().take(34).collect();
    let base = base.trim_end();
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str, name: &str) -> VpnProfileMeta {
        VpnProfileMeta {
            id: id.to_string(),
            name: name.to_string(),
            provider: "proton".to_string(),
            endpoint_host: "192.0.2.1".to_string(),
            endpoint_port: 51820,
            config_hash: None,
        }
    }

    #[test]
    fn detects_proton_style_names() {
        for (name, code) in [
            ("JP-FREE#12", "JP"),
            ("wg-NL-FREE-3", "NL"),
            ("NO-FREE-1", "NO"),
            ("US-FREE-7", "US"),
            ("SG - Laksa", "SG"),
            ("Los Angeles 2", "US"),
        ] {
            assert_eq!(country_code(&profile("a", name)), Some(code), "{name}");
        }
        assert_eq!(country_code(&profile("a", "My server")), None);
    }

    #[test]
    fn every_known_place_has_a_country() {
        for place in crate::isolation::PLACES {
            if place.timezone != "UTC" {
                assert!(
                    timezone_country(place.timezone).is_some(),
                    "{} has no country",
                    place.timezone
                );
            }
        }
    }

    #[test]
    fn next_server_stays_in_country_and_wraps() {
        let list = [
            profile("j1", "JP-FREE-1"),
            profile("s1", "SG-FREE-1"),
            profile("j2", "JP-FREE-2"),
            profile("j3", "JP-FREE-3"),
        ];
        let next = |id: &str| next_server(&list, id, |_| false).map(|p| p.id.as_str());
        assert_eq!(next("j1"), Some("j2"));
        assert_eq!(next("j3"), Some("j1"));
        assert_eq!(next("s1"), None);
        assert_eq!(next("gone"), None);
        let skipped = next_server(&list, "j1", |p| p.id == "j2").map(|p| p.id.as_str());
        assert_eq!(skipped, Some("j3"));
        assert!(next_server(&list, "j1", |p| p.id != "j1").is_none());
    }

    #[test]
    fn unknown_country_never_fails_over() {
        let list = [profile("a", "Server one"), profile("b", "Server two")];
        assert!(next_server(&list, "a", |_| false).is_none());
    }

    #[test]
    fn names_come_from_files_and_stay_unique() {
        assert_eq!(
            name_from_path(r"C:\Users\me\Downloads\JP-FREE-1.conf"),
            "JP-FREE-1"
        );
        assert_eq!(name_from_path("/tmp/nl.free.CONF"), "nl.free");
        assert_eq!(name_from_path(".conf"), "VPN profile");
        let list = [profile("a", "JP"), profile("b", "JP (2)")];
        assert_eq!(unique_name(&list, "JP"), "JP (3)");
        assert_eq!(unique_name(&list, "SG"), "SG");
        let long = "x".repeat(40);
        let renamed = unique_name(&[profile("a", &long)], &long);
        assert_eq!(
            crate::wgconf::sanitize_name(&renamed, "VPN profile"),
            renamed
        );
    }
}
