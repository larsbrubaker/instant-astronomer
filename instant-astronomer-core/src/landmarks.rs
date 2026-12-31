//! Named star patterns the search can find beyond single stars: the 88
//! constellations and the well-known asterisms (Big Dipper, Orion's Belt, …).
//!
//! A constellation with line art in [`CONSTELLATION_LINES`] is placed at the
//! centre of its drawn stars, so the finder lands on the figure the user sees.
//! The others have no figure yet and carry an approximate centre here.

use std::f64::consts::PI;
use std::sync::OnceLock;

use nalgebra::Vector3;

use crate::math::EquatorialCoords;
use crate::stars::{all_stars, CONSTELLATION_LINES};

/// A pattern made of catalog stars, placed at the centre of them.
struct Asterism {
    name: &'static str,
    /// Other names people type for it.
    also: &'static [&'static str],
    /// Member stars, by catalog name.
    stars: &'static [&'static str],
}

const ASTERISMS: &[Asterism] = &[
    Asterism {
        name: "Big Dipper",
        also: &["Plough", "Plow", "Starry Plough", "Charles's Wain"],
        stars: &["Dubhe", "Merak", "Phecda", "Megrez", "Alioth", "Mizar", "Alkaid"],
    },
    Asterism {
        name: "Little Dipper",
        also: &[],
        stars: &["Polaris", "Yildun", "Kochab", "Pherkad"],
    },
    Asterism {
        name: "Orion's Belt",
        also: &["Three Kings", "Three Sisters", "Belt of Orion"],
        stars: &["Alnitak", "Alnilam", "Mintaka"],
    },
    Asterism {
        name: "Pleiades",
        also: &["Seven Sisters", "M45", "Subaru"],
        stars: &["Alcyone", "Maia", "Electra", "Merope", "Atlas"],
    },
    Asterism {
        name: "Summer Triangle",
        also: &[],
        stars: &["Vega", "Deneb", "Altair"],
    },
    Asterism {
        name: "Winter Triangle",
        also: &[],
        stars: &["Sirius", "Procyon", "Betelgeuse"],
    },
    Asterism {
        name: "Winter Hexagon",
        also: &["Winter Circle"],
        stars: &["Sirius", "Rigel", "Aldebaran", "Capella", "Pollux", "Procyon"],
    },
    Asterism {
        name: "Spring Triangle",
        also: &[],
        stars: &["Arcturus", "Spica", "Regulus"],
    },
    Asterism {
        name: "Great Square of Pegasus",
        also: &["Square of Pegasus"],
        stars: &["Alpheratz", "Scheat", "Markab", "Algenib"],
    },
    Asterism {
        name: "Northern Cross",
        also: &[],
        stars: &["Deneb", "Sadr", "Gienah", "Aljanah", "Albireo"],
    },
    Asterism {
        name: "Teapot",
        also: &[],
        stars: &[
            "Kaus Australis",
            "Kaus Media",
            "Kaus Borealis",
            "Nunki",
            "Ascella",
            "Alnasl",
        ],
    },
    Asterism {
        name: "False Cross",
        also: &[],
        stars: &["Avior", "Aspidiske", "Alsephina", "Markeb"],
    },
];

/// Everyday names for the constellations people know by them.
const CONSTELLATION_ALIASES: &[(&str, &[&str])] = &[
    ("Aquarius", &["Water Bearer"]),
    ("Aquila", &["Eagle"]),
    ("Aries", &["Ram"]),
    ("Auriga", &["Charioteer"]),
    ("Bootes", &["Herdsman"]),
    ("Cancer", &["Crab"]),
    ("Canis Major", &["Great Dog"]),
    ("Canis Minor", &["Little Dog"]),
    ("Capricornus", &["Capricorn", "Sea Goat"]),
    ("Cassiopeia", &["The W"]),
    ("Centaurus", &["Centaur"]),
    ("Cetus", &["Whale"]),
    ("Corona Borealis", &["Northern Crown"]),
    ("Corona Australis", &["Southern Crown"]),
    ("Corvus", &["Crow"]),
    ("Crux", &["Southern Cross"]),
    ("Cygnus", &["Swan"]),
    ("Delphinus", &["Dolphin"]),
    ("Draco", &["Dragon"]),
    ("Gemini", &["Twins"]),
    ("Leo", &["Lion"]),
    ("Lepus", &["Hare"]),
    ("Libra", &["Scales"]),
    ("Lyra", &["Harp"]),
    ("Monoceros", &["Unicorn"]),
    ("Ophiuchus", &["Serpent Bearer"]),
    ("Orion", &["Hunter"]),
    ("Pegasus", &["Winged Horse"]),
    ("Pisces", &["Fishes"]),
    ("Sagittarius", &["Archer"]),
    ("Scorpius", &["Scorpio", "Scorpion"]),
    ("Taurus", &["Bull"]),
    ("Ursa Major", &["Great Bear", "Big Bear"]),
    ("Ursa Minor", &["Little Bear"]),
    ("Virgo", &["Maiden"]),
];

/// Constellations with no line art yet: name, then the approximate centre as
/// RA in hours and Dec in degrees (J2000). Serpens, which is in two pieces,
/// is placed at its head.
const UNDRAWN_CONSTELLATIONS: &[(&str, f64, f64)] = &[
    ("Antlia", 10.27, -32.5),
    ("Apus", 16.14, -75.3),
    ("Ara", 17.37, -56.6),
    ("Caelum", 4.70, -37.9),
    ("Camelopardalis", 8.86, 69.4),
    ("Canes Venatici", 13.12, 40.1),
    ("Carina", 8.70, -63.2),
    ("Chamaeleon", 10.69, -79.2),
    ("Circinus", 14.58, -63.0),
    ("Columba", 5.86, -35.1),
    ("Coma Berenices", 12.79, 23.3),
    ("Corona Australis", 18.65, -41.1),
    ("Corvus", 12.44, -18.4),
    ("Crater", 11.40, -15.9),
    ("Delphinus", 20.69, 11.7),
    ("Dorado", 5.24, -59.4),
    ("Equuleus", 21.19, 7.8),
    ("Eridanus", 3.30, -28.8),
    ("Fornax", 2.80, -31.6),
    ("Grus", 22.46, -46.4),
    ("Horologium", 3.28, -53.3),
    ("Hydra", 11.61, -14.5),
    ("Hydrus", 2.34, -70.0),
    ("Indus", 21.97, -59.7),
    ("Lacerta", 22.46, 46.0),
    ("Leo Minor", 10.25, 32.1),
    ("Lupus", 15.22, -42.7),
    ("Lynx", 7.99, 47.5),
    ("Mensa", 5.42, -77.5),
    ("Microscopium", 20.96, -36.3),
    ("Monoceros", 7.06, 0.3),
    ("Musca", 12.59, -70.2),
    ("Norma", 15.90, -51.4),
    ("Octans", 23.00, -82.2),
    ("Pavo", 19.61, -65.8),
    ("Phoenix", 0.93, -48.6),
    ("Pictor", 5.71, -53.5),
    ("Pisces", 0.48, 13.7),
    ("Piscis Austrinus", 22.28, -30.6),
    ("Puppis", 7.26, -31.2),
    ("Pyxis", 8.95, -27.4),
    ("Reticulum", 3.92, -60.0),
    ("Sagitta", 19.65, 18.9),
    ("Sculptor", 0.44, -32.1),
    ("Scutum", 18.67, -9.9),
    ("Serpens", 15.77, 10.1),
    ("Sextans", 10.27, -2.6),
    ("Telescopium", 19.33, -51.0),
    ("Triangulum", 2.18, 31.5),
    ("Triangulum Australe", 16.08, -65.4),
    ("Tucana", 23.78, -65.8),
    ("Vela", 9.58, -47.2),
    ("Volans", 7.80, -69.8),
    ("Vulpecula", 20.23, 24.4),
];

/// A searchable star pattern.
pub(crate) struct Landmark {
    pub name: &'static str,
    /// Other names that find it.
    pub also: &'static [&'static str],
    pub category: &'static str,
    pub coords: EquatorialCoords,
}

/// Every asterism, then every constellation. Built once: the results list
/// searches them on every frame.
pub(crate) fn landmarks() -> &'static [Landmark] {
    static LANDMARKS: OnceLock<Vec<Landmark>> = OnceLock::new();
    LANDMARKS.get_or_init(build_landmarks)
}

fn build_landmarks() -> Vec<Landmark> {
    let mut out = Vec::new();
    for a in ASTERISMS {
        let coords = centre_of(|star| a.stars.contains(&star.name));
        if let Some(coords) = coords {
            out.push(Landmark { name: a.name, also: a.also, category: "Asterism", coords });
        }
    }

    let mut constellation = |name: &'static str, coords| {
        let also = CONSTELLATION_ALIASES
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(&[][..], |(_, also)| also);
        out.push(Landmark { name, also, category: "Constellation", coords });
    };
    let mut seen: Vec<&str> = Vec::new();
    for line in CONSTELLATION_LINES {
        if seen.contains(&line.constellation_name) {
            continue;
        }
        seen.push(line.constellation_name);
        if let Some(coords) = constellation_centroid(line.constellation_name) {
            constellation(line.constellation_name, coords);
        }
    }
    for &(name, ra_hours, dec_deg) in UNDRAWN_CONSTELLATIONS {
        let coords = EquatorialCoords { ra: ra_hours * PI / 12.0, dec: dec_deg.to_radians() };
        constellation(name, coords);
    }
    out
}

/// Centre of the stars a constellation's line art joins. `None` if it has none.
fn constellation_centroid(name: &str) -> Option<EquatorialCoords> {
    centre_of(|star| {
        CONSTELLATION_LINES.iter().any(|l| {
            l.constellation_name == name && (l.from_id == star.id || l.to_id == star.id)
        })
    })
}

/// Centre of the catalog stars `is_member` picks: the direction of the sum of
/// their unit vectors, so it is right across the RA = 0/2π seam.
fn centre_of(is_member: impl Fn(&crate::math::Star) -> bool) -> Option<EquatorialCoords> {
    let sum = all_stars()
        .iter()
        .filter(|s| is_member(s))
        .fold(Vector3::zeros(), |sum, s| sum + unit_vector(s.coords));
    let r = sum.norm();
    (r > 1e-9).then(|| EquatorialCoords {
        ra: sum.y.atan2(sum.x).rem_euclid(2.0 * PI),
        dec: (sum.z / r).asin(),
    })
}

/// Equatorial (RA/Dec) to a unit vector: X toward (RA=0, Dec=0), Z toward the
/// north celestial pole.
fn unit_vector(c: EquatorialCoords) -> Vector3<f64> {
    let cd = c.dec.cos();
    Vector3::new(cd * c.ra.cos(), cd * c.ra.sin(), c.dec.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn star(name: &str) -> Vector3<f64> {
        let s = all_stars().iter().find(|s| s.name == name);
        unit_vector(s.unwrap_or_else(|| panic!("no star {name}")).coords)
    }

    fn separation_deg(a: &str, b: &str) -> f64 {
        star(a).dot(&star(b)).clamp(-1.0, 1.0).acos().to_degrees()
    }

    #[test]
    fn all_88_constellations_are_listed_once() {
        let mut names: Vec<_> = landmarks()
            .iter()
            .filter(|l| l.category == "Constellation")
            .map(|l| l.name)
            .collect();
        assert_eq!(names.len(), 88);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 88, "a constellation is listed twice");
        for (name, _) in CONSTELLATION_ALIASES {
            assert!(names.contains(name), "alias for unknown constellation {name}");
        }
    }

    #[test]
    fn every_asterism_star_is_in_the_catalog() {
        for a in ASTERISMS {
            for name in a.stars {
                star(name);
            }
        }
    }

    #[test]
    fn orion_centroid_sits_among_its_stars() {
        let c = constellation_centroid("Orion").expect("Orion has member stars");
        assert!((1.2..1.7).contains(&c.ra), "Orion centroid RA: {}", c.ra);
        assert!((-0.3..0.3).contains(&c.dec), "Orion centroid Dec: {}", c.dec);
    }

    #[test]
    fn unknown_constellation_has_no_centroid() {
        assert!(constellation_centroid("Nonexistent").is_none());
    }

    /// The seed catalog had stars up to 3° out of place, which bent the
    /// dipper's bowl and Orion's Belt. Known separations, in degrees.
    #[test]
    fn dipper_and_belt_have_their_real_shape() {
        for (a, b, deg) in [
            ("Dubhe", "Merak", 5.4),
            ("Merak", "Phecda", 7.9),
            ("Phecda", "Megrez", 4.5),
            ("Megrez", "Dubhe", 10.2),
            ("Alioth", "Mizar", 4.4),
            ("Mizar", "Alkaid", 6.7),
            ("Mintaka", "Alnilam", 1.4),
            ("Alnilam", "Alnitak", 1.4),
            ("Castor", "Pollux", 4.5),
        ] {
            let got = separation_deg(a, b);
            assert!((got - deg).abs() < 0.15, "{a}–{b}: {got:.2}°, expected {deg}°");
        }
    }
}
