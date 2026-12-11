//! Domain model: trends, catalog items, scenes and their time series.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// The cultural field a trend lives in.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Fashion,
    Music,
    Art,
    Culture,
    Subculture,
}

impl Domain {
    pub const ALL: [Domain; 5] = [
        Domain::Fashion,
        Domain::Music,
        Domain::Art,
        Domain::Culture,
        Domain::Subculture,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Domain::Fashion => "Fashion",
            Domain::Music => "Music",
            Domain::Art => "Art",
            Domain::Culture => "Culture",
            Domain::Subculture => "Subculture",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Domain::Fashion => "fashion",
            Domain::Music => "music",
            Domain::Art => "art",
            Domain::Culture => "culture",
            Domain::Subculture => "subculture",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Domain::Fashion => "FSH",
            Domain::Music => "MSC",
            Domain::Art => "ART",
            Domain::Culture => "CLT",
            Domain::Subculture => "SUB",
        }
    }
}

impl FromStr for Domain {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Domain::ALL
            .into_iter()
            .find(|d| d.slug().eq_ignore_ascii_case(s.trim()))
            .ok_or_else(|| format!("unknown domain `{s}`"))
    }
}

/// A calendar month, serialised as `"YYYY-MM"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Period {
    pub year: i32,
    pub month: u8,
}

impl Period {
    pub const fn new(year: i32, month: u8) -> Self {
        Self { year, month }
    }

    /// Months since year 0, handy for arithmetic.
    pub fn index(self) -> i32 {
        self.year * 12 + self.month as i32 - 1
    }

    pub fn from_index(i: i32) -> Self {
        Self {
            year: i.div_euclid(12),
            month: (i.rem_euclid(12) + 1) as u8,
        }
    }

    pub fn add_months(self, n: i32) -> Self {
        Self::from_index(self.index() + n)
    }

    /// Short editorial label, e.g. `MAR 26`.
    pub fn short(self) -> String {
        const M: [&str; 12] = [
            "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
        ];
        format!("{} {:02}", M[(self.month - 1) as usize], self.year.rem_euclid(100))
    }
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl FromStr for Period {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (y, m) = s.split_once('-').ok_or_else(|| format!("bad period `{s}`"))?;
        let year = y.parse().map_err(|_| format!("bad year in `{s}`"))?;
        let month: u8 = m.parse().map_err(|_| format!("bad month in `{s}`"))?;
        if !(1..=12).contains(&month) {
            return Err(format!("month out of range in `{s}`"));
        }
        Ok(Self { year, month })
    }
}

impl Serialize for Period {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Period {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// One month of signal for a trend.
///
/// * `niche` — attention inside the core community (forums, Bandcamp tags, zines,
///   small-venue line-ups, resale archives), normalised 0‥100.
/// * `mainstream` — mass-market reach (fast fashion SKUs, chart/playlist placement,
///   mainstream press, viral short-video volume), normalised 0‥100.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SignalPoint {
    pub period: Period,
    pub niche: f32,
    pub mainstream: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Trend {
    pub id: String,
    pub name: String,
    pub domain: Domain,
    pub genres: Vec<String>,
    pub tagline: String,
    pub description: String,
    /// Cities, platforms or regions where the signal is strongest.
    pub origin: String,
    /// What it borrows from: eras, movements, predecessors.
    pub roots: String,
    pub tags: Vec<String>,
    /// Key designers, artists, labels or works to study.
    pub references: Vec<String>,
    /// Hex colours for the moodboard.
    pub palette: Vec<String>,
    /// Ids of adjacent trends.
    pub related: Vec<String>,
    /// Monthly signal, oldest first.
    pub signals: Vec<SignalPoint>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum CatalogKind {
    Garment,
    Label,
    Record,
    Artist,
    Artwork,
    Film,
    Reading,
    Object,
    Place,
}

impl CatalogKind {
    pub const ALL: [CatalogKind; 9] = [
        CatalogKind::Garment,
        CatalogKind::Label,
        CatalogKind::Record,
        CatalogKind::Artist,
        CatalogKind::Artwork,
        CatalogKind::Film,
        CatalogKind::Reading,
        CatalogKind::Object,
        CatalogKind::Place,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CatalogKind::Garment => "Garment",
            CatalogKind::Label => "Label",
            CatalogKind::Record => "Record",
            CatalogKind::Artist => "Artist",
            CatalogKind::Artwork => "Artwork",
            CatalogKind::Film => "Film",
            CatalogKind::Reading => "Reading",
            CatalogKind::Object => "Object",
            CatalogKind::Place => "Place",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            CatalogKind::Garment => "garment",
            CatalogKind::Label => "label",
            CatalogKind::Record => "record",
            CatalogKind::Artist => "artist",
            CatalogKind::Artwork => "artwork",
            CatalogKind::Film => "film",
            CatalogKind::Reading => "reading",
            CatalogKind::Object => "object",
            CatalogKind::Place => "place",
        }
    }
}

impl FromStr for CatalogKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        CatalogKind::ALL
            .into_iter()
            .find(|k| k.slug().eq_ignore_ascii_case(s.trim()))
            .ok_or_else(|| format!("unknown catalog kind `{s}`"))
    }
}

/// How hard it is to get in.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum PriceBand {
    /// Thrift, DIY, free.
    Thrift,
    Mid,
    Investment,
    /// Archive / collector market.
    Archive,
}

impl PriceBand {
    pub fn label(self) -> &'static str {
        match self {
            PriceBand::Thrift => "$ thrift / DIY",
            PriceBand::Mid => "$$ mid",
            PriceBand::Investment => "$$$ investment",
            PriceBand::Archive => "◆ archive",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            PriceBand::Thrift => "thrift",
            PriceBand::Mid => "mid",
            PriceBand::Investment => "investment",
            PriceBand::Archive => "archive",
        }
    }
}

impl FromStr for PriceBand {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [PriceBand::Thrift, PriceBand::Mid, PriceBand::Investment, PriceBand::Archive]
            .into_iter()
            .find(|p| p.slug().eq_ignore_ascii_case(s.trim()))
            .ok_or_else(|| format!("unknown price band `{s}`"))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CatalogItem {
    pub id: String,
    pub trend_id: String,
    pub kind: CatalogKind,
    pub title: String,
    pub creator: Option<String>,
    pub year: Option<u16>,
    pub note: String,
    pub price: Option<PriceBand>,
}

/// A cross-domain constellation: the fashion, music, art and rituals that travel together.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub manifesto: String,
    pub cities: Vec<String>,
    pub trend_ids: Vec<String>,
    pub palette: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Dataset {
    /// Last month with observed data.
    pub as_of: Period,
    /// Free-text provenance note.
    pub source: String,
    pub trends: Vec<Trend>,
    pub catalog: Vec<CatalogItem>,
    pub scenes: Vec<Scene>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_arithmetic_and_serde() {
        let p = Period::new(2026, 11);
        assert_eq!(p.add_months(2), Period::new(2027, 1));
        assert_eq!(p.add_months(-11), Period::new(2025, 12));
        assert_eq!(p.to_string(), "2026-11");
        assert_eq!(p.short(), "NOV 26");
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, "\"2026-11\"");
        assert_eq!(serde_json::from_str::<Period>(&json).unwrap(), p);
        assert!("2026-13".parse::<Period>().is_err());
    }

    #[test]
    fn enums_parse_from_slug() {
        assert_eq!("Music".parse::<Domain>().unwrap(), Domain::Music);
        assert_eq!("record".parse::<CatalogKind>().unwrap(), CatalogKind::Record);
        assert!("pop".parse::<Domain>().is_err());
    }
}
