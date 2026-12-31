//! Object search: match a free-text query against the catalog of named
//! stars, Solar System bodies, constellations and asterisms, and resolve a chosen
//! target back to live equatorial coordinates for the on-sky finder.
//!
//! Mirrors the city-search backend in [`crate::cities`] but for celestial
//! objects. The search UI ([`crate::search_panel`]) calls
//! [`search_objects`] on every keystroke and stores the chosen
//! [`SearchTarget`]; the sky view ([`crate::widgets::sky_view`]) then calls
//! [`resolve_target_coords`] every frame to draw the "where do I point?"
//! finder. Keeping the catalog math here means both consumers agree on how
//! a name maps to a sky position.

use crate::landmarks::landmarks;
use crate::math::EquatorialCoords;
use crate::stars::{all_stars, calculate_solar_system_bodies, SPACECRAFT};

/// How a [`SearchTarget`] resolves back to equatorial coordinates.
#[derive(Debug, Clone)]
pub enum SearchKind {
    /// Fixed J2000 coordinates. Stars and constellation centroids don't
    /// move on human timescales, so we snapshot them at selection time.
    Fixed(EquatorialCoords),
    /// A Solar System body (Sun / Moon / planet). Re-resolved by name from
    /// the ephemeris every frame because it drifts across the sky.
    SolarSystem,
}

/// A selectable search result: a display `name`, the `kind` used to
/// resolve a live direction, and a short `category` label for the list.
#[derive(Debug, Clone)]
pub struct SearchTarget {
    pub name: String,
    pub kind: SearchKind,
    /// Short category label shown in the results list ("Star", "Planet",
    /// "Constellation", "Asterism", "Sun", "Moon").
    pub category: &'static str,
}

impl SearchTarget {
    /// Whether this is a group of stars rather than one object.
    pub fn is_pattern(&self) -> bool {
        matches!(self.category, "Asterism" | "Constellation")
    }
}

/// Maximum number of results surfaced in the live list. Keeps the overlay
/// compact and the per-keystroke scan bounded.
pub const MAX_RESULTS: usize = 8;

/// Text as the matcher compares it: lower case, single spaces, no
/// apostrophes (typed straight, curly or not at all) and no leading "the".
fn normalize(text: &str) -> String {
    let plain: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}' | '\u{2018}'))
        .map(|c| if c == '\u{f6}' { 'o' } else { c }) // Boötes
        .collect();
    let words = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.strip_prefix("the ") {
        // "the w" (Cassiopeia) keeps its article: "w" alone says nothing.
        Some(rest) if rest.len() > 1 => rest.to_string(),
        _ => words,
    }
}

/// Rank a candidate name against a [`normalize`]d query: `Some(0)` for the
/// whole name, `Some(1)` for a prefix, `Some(2)` for a substring, `None` when
/// it doesn't match at all.
fn match_rank(name: &str, query: &str) -> Option<u8> {
    let name = normalize(name);
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if name.contains(query) {
        Some(2)
    } else {
        None
    }
}

/// Short category label for a Solar System body name.
fn solar_category(name: &str) -> &'static str {
    match name {
        "Sun" => "Sun",
        "Moon" => "Moon",
        _ => "Planet",
    }
}

/// Search the celestial catalog for objects matching `query`.
///
/// Matches (case-insensitive) across named Solar System bodies, tracked
/// spacecraft, named stars, asterisms and constellations, by their everyday
/// names too. A whole-name match ranks first, then prefix matches, then
/// substring matches; within a rank, ordering follows the scan
/// order (bodies, then spacecraft, stars, asterisms and constellations) which
/// roughly tracks how interesting each hit is. Returns at most
/// [`MAX_RESULTS`] entries. `now_ms` is needed to place the Solar System
/// bodies so they can be matched by name.
pub fn search_objects(query: &str, now_ms: i64) -> Vec<SearchTarget> {
    let q = normalize(query);
    if q.is_empty() {
        return Vec::new();
    }

    // (rank, target). A stable sort by rank keeps prefix hits ahead of
    // substring hits while preserving the bodies → stars → constellations
    // insertion order within each rank.
    let mut scored: Vec<(u8, SearchTarget)> = Vec::new();

    for body in calculate_solar_system_bodies(now_ms) {
        if let Some(rank) = match_rank(body.name, &q) {
            scored.push((
                rank,
                SearchTarget {
                    name: body.name.to_string(),
                    kind: SearchKind::SolarSystem,
                    category: solar_category(body.name),
                },
            ));
        }
    }

    for craft in SPACECRAFT {
        if let Some(rank) = match_rank(craft.name, &q) {
            scored.push((
                rank,
                SearchTarget {
                    name: craft.name.to_string(),
                    kind: SearchKind::Fixed(craft.coords),
                    category: "Spacecraft",
                },
            ));
        }
    }

    for star in all_stars() {
        if let Some(rank) = match_rank(star.name, &q) {
            scored.push((
                rank,
                SearchTarget {
                    name: star.name.to_string(),
                    kind: SearchKind::Fixed(star.coords),
                    category: "Star",
                },
            ));
        }
    }

    for mark in landmarks() {
        // The best of its names; on a tie the proper name, which comes first.
        let best = std::iter::once(&mark.name)
            .chain(mark.also)
            .filter_map(|n| match_rank(n, &q).map(|rank| (rank, *n)))
            .min_by_key(|(rank, _)| *rank);
        if let Some((rank, matched)) = best {
            let name = if matched == mark.name {
                mark.name.to_string()
            } else {
                format!("{} ({matched})", mark.name)
            };
            scored.push((
                rank,
                SearchTarget {
                    name,
                    kind: SearchKind::Fixed(mark.coords),
                    category: mark.category,
                },
            ));
        }
    }

    scored.sort_by_key(|(rank, _)| *rank);
    scored.into_iter().take(MAX_RESULTS).map(|(_, t)| t).collect()
}

/// Resolve a target back to current equatorial coordinates. `Fixed`
/// targets return their snapshot; `SolarSystem` targets re-run the
/// ephemeris at `now_ms` and look themselves up by name.
pub fn resolve_target_coords(target: &SearchTarget, now_ms: i64) -> Option<EquatorialCoords> {
    match &target.kind {
        SearchKind::Fixed(coords) => Some(*coords),
        SearchKind::SolarSystem => calculate_solar_system_bodies(now_ms)
            .into_iter()
            .find(|b| b.name == target.name)
            .map(|b| b.coords),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // J2000 epoch (2000-01-01T12:00:00Z) — fixed so the planet matches are
    // deterministic.
    const NOW: i64 = 946_728_000_000;

    #[test]
    fn finds_a_star_by_prefix() {
        let results = search_objects("sir", NOW);
        assert!(
            results.iter().any(|t| t.name == "Sirius" && t.category == "Star"),
            "expected Sirius in {:?}",
            results.iter().map(|t| &t.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn finds_a_planet_by_prefix() {
        let results = search_objects("ven", NOW);
        let venus = results.iter().find(|t| t.name == "Venus");
        let venus = venus.expect("Venus should be found");
        assert_eq!(venus.category, "Planet");
        assert!(matches!(venus.kind, SearchKind::SolarSystem));
    }

    #[test]
    fn finds_voyager_spacecraft_by_prefix() {
        let results = search_objects("voyager", NOW);
        for expected in ["Voyager 1", "Voyager 2"] {
            let craft = results
                .iter()
                .find(|t| t.name == expected)
                .unwrap_or_else(|| {
                    panic!(
                        "expected {expected} in {:?}",
                        results.iter().map(|t| &t.name).collect::<Vec<_>>()
                    )
                });
            assert_eq!(craft.category, "Spacecraft");
            // Fixed snapshot — the finder resolves it without an ephemeris.
            assert!(matches!(craft.kind, SearchKind::Fixed(_)));
            assert!(resolve_target_coords(craft, NOW).is_some());
        }
    }

    #[test]
    fn finds_a_constellation_by_prefix() {
        let results = search_objects("ori", NOW);
        let orion = results
            .iter()
            .find(|t| t.name == "Orion")
            .expect("Orion should be found");
        assert_eq!(orion.category, "Constellation");
        assert!(matches!(orion.kind, SearchKind::Fixed(_)));
    }

    #[test]
    fn empty_query_returns_nothing() {
        assert!(search_objects("", NOW).is_empty());
        assert!(search_objects("   ", NOW).is_empty());
    }

    #[test]
    fn prefix_matches_rank_before_substring_matches() {
        // "an" matches Antares/Andromeda (prefix) and several stars that
        // merely contain "an". Every prefix hit must precede every
        // substring-only hit.
        let results = search_objects("an", NOW);
        let mut seen_substring_only = false;
        for t in &results {
            if t.name.to_lowercase().starts_with("an") {
                assert!(
                    !seen_substring_only,
                    "prefix match {} appeared after a substring-only match",
                    t.name
                );
            } else {
                seen_substring_only = true;
            }
        }
    }

    #[test]
    fn results_are_capped() {
        // A very common substring should overflow the cap and be trimmed.
        let results = search_objects("a", NOW);
        assert!(results.len() <= MAX_RESULTS);
    }

    #[test]
    fn resolve_solar_target_by_name() {
        let target = SearchTarget {
            name: "Mars".to_string(),
            kind: SearchKind::SolarSystem,
            category: "Planet",
        };
        assert!(resolve_target_coords(&target, NOW).is_some());
    }

    #[test]
    fn resolve_fixed_target_returns_snapshot() {
        let coords = EquatorialCoords { ra: 1.0, dec: 0.5 };
        let target = SearchTarget {
            name: "Whatever".to_string(),
            kind: SearchKind::Fixed(coords),
            category: "Star",
        };
        let resolved = resolve_target_coords(&target, NOW).expect("fixed always resolves");
        assert!((resolved.ra - coords.ra).abs() < 1e-12);
        assert!((resolved.dec - coords.dec).abs() < 1e-12);
    }

    #[test]
    fn finds_the_big_dipper_and_other_asterisms() {
        for (query, name) in [
            ("big dipper", "Big Dipper"),
            ("the Big Dipper", "Big Dipper"),
            ("  big  dipper ", "Big Dipper"),
            ("dipper", "Big Dipper"),
            ("orions belt", "Orion's Belt"),
            ("orion\u{2019}s belt", "Orion's Belt"),
            ("summer tri", "Summer Triangle"),
            ("cassiopeia", "Cassiopeia"),
            ("bo\u{f6}tes", "Bootes"),
            ("delphinus", "Delphinus"),
        ] {
            let results = search_objects(query, NOW);
            assert_eq!(results.first().map(|t| t.name.as_str()), Some(name), "{query:?}");
        }
    }

    #[test]
    fn everyday_names_find_the_pattern_and_say_which_name_matched() {
        for (query, name) in [
            ("plough", "Big Dipper (Plough)"),
            ("great bear", "Ursa Major (Great Bear)"),
            ("southern cross", "Crux (Southern Cross)"),
            ("seven sisters", "Pleiades (Seven Sisters)"),
        ] {
            let results = search_objects(query, NOW);
            assert_eq!(results.first().map(|t| t.name.as_str()), Some(name), "{query:?}");
        }
    }

    #[test]
    fn only_star_groups_are_patterns() {
        assert!(search_objects("big dipper", NOW)[0].is_pattern());
        assert!(search_objects("orion", NOW)[0].is_pattern());
        assert!(!search_objects("vega", NOW)[0].is_pattern());
        assert!(!search_objects("mars", NOW)[0].is_pattern());
    }

    #[test]
    fn an_exact_name_comes_before_longer_ones() {
        assert_eq!(search_objects("leo", NOW)[0].name, "Leo");
        assert_eq!(search_objects("ara", NOW)[0].name, "Ara");
        assert_eq!(search_objects("orion", NOW)[0].name, "Orion");
    }
}
