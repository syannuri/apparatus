//! Curated starter dataset.
//!
//! Editorial content (descriptions, references, catalog) is hand-written. The
//! monthly signals are **modelled** from a per-trend lifecycle curve so the app
//! works end-to-end before real ingestion is wired up (see README → Data roadmap).

use crate::model::*;

pub const START: Period = Period::new(2024, 1);
pub const AS_OF: Period = Period::new(2026, 12);

/// Lifecycle curve used to synthesise a trend's signal history.
#[derive(Clone, Copy)]
struct Curve {
    /// Month index (0 = START) at which niche attention reaches half its cap.
    onset: f32,
    rate: f32,
    cap: f32,
    /// Months between niche onset and mainstream onset.
    lag: f32,
    mainstream_cap: f32,
    /// Optional (month, points lost per month) after which the niche walks away.
    fade: Option<(f32, f32)>,
}

const fn curve(onset: f32, rate: f32, cap: f32, lag: f32, mainstream_cap: f32) -> Curve {
    Curve { onset, rate, cap, lag, mainstream_cap, fade: None }
}

impl Curve {
    const fn fade(mut self, from: f32, per_month: f32) -> Self {
        self.fade = Some((from, per_month));
        self
    }

    fn sample(&self, id: &str) -> Vec<SignalPoint> {
        let months = AS_OF.index() - START.index() + 1;
        let logistic = |t: f32, mid: f32, rate: f32, cap: f32| cap / (1.0 + (-rate * (t - mid)).exp());
        (0..months)
            .map(|i| {
                let t = i as f32;
                let mainstream = logistic(t, self.onset + self.lag, self.rate * 0.8, self.mainstream_cap);
                let mut niche = logistic(t, self.onset, self.rate, self.cap) * (1.0 - 0.45 * mainstream / 100.0);
                if let Some((from, per)) = self.fade {
                    niche -= per * (t - from).max(0.0);
                }
                SignalPoint {
                    period: START.add_months(i),
                    niche: (niche + noise(id, i, 2.5)).clamp(0.0, 100.0),
                    mainstream: (mainstream + noise(id, i + 1000, 1.5)).clamp(0.0, 100.0),
                }
            })
            .collect()
    }
}

/// Deterministic pseudo-noise in [-amp, amp] (FNV-1a hash).
fn noise(id: &str, i: i32, amp: f32) -> f32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in id.bytes().chain(i.to_le_bytes()) {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    ((h % 10_000) as f32 / 10_000.0 * 2.0 - 1.0) * amp
}

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

struct T {
    id: &'static str,
    name: &'static str,
    domain: Domain,
    genres: &'static [&'static str],
    tagline: &'static str,
    description: &'static str,
    origin: &'static str,
    roots: &'static str,
    tags: &'static [&'static str],
    references: &'static [&'static str],
    palette: &'static [&'static str],
    related: &'static [&'static str],
    curve: Curve,
}

use Domain::*;

const TRENDS: &[T] = &[
    // ───────────────────────────── FASHION ─────────────────────────────
    T {
        id: "concrete-monastic",
        name: "Concrete Monastic",
        domain: Fashion,
        genres: &["Quiet Avant-Garde", "Minimalism"],
        tagline: "Robes, raw linen and a vow of visual silence.",
        description: "Undyed, wrapped, layered silhouettes that read more monastery than runway. Logos vanish; drape, weight and texture do the talking. A reaction to hype cycles and quiet-luxury price tags alike: the goal is to look like you opted out.",
        origin: "Seoul · Antwerp · Kyoto",
        roots: "Yohji Yamamoto's 80s black, Margiela artisanal, Buddhist samue workwear",
        tags: &["undyed", "wrap", "robe", "layering", "tabi", "linen"],
        references: &["Yohji Yamamoto", "Lemaire", "Post Archive Faction", "Jil Sander (Raf Simons era)"],
        palette: &["#D8D2C4", "#8C857A", "#2B2A28", "#F2EFE8"],
        related: &["visible-mending", "dumbphone", "listening-bars"],
        curve: curve(28.0, 0.22, 82.0, 16.0, 70.0),
    },
    T {
        id: "visible-mending",
        name: "Visible Mending",
        domain: Fashion,
        genres: &["Boro", "Sashiko", "Repair Culture"],
        tagline: "The repair is the design.",
        description: "Contrast darning, sashiko running stitch and boro-style patch layers that make a garment's history visible. Part craft, part protest against disposable fashion — every hole becomes a signature.",
        origin: "Tokyo · Portland · Yogyakarta",
        roots: "Edo-period boro textiles, punk DIY, 70s make-do-and-mend",
        tags: &["sashiko", "boro", "darning", "repair", "indigo", "slow fashion"],
        references: &["Kapital", "Visvim", "Katrina Rodabaugh", "Bode"],
        palette: &["#1E2A44", "#3F5A82", "#E9E3D3", "#B5482F"],
        related: &["patchwork-upcycle", "proof-of-hand", "concrete-monastic"],
        curve: curve(20.0, 0.18, 85.0, 15.0, 62.0),
    },
    T {
        id: "whimsigoth",
        name: "Whimsigoth Revival",
        domain: Fashion,
        genres: &["Gothic Romance", "90s Witchcore"],
        tagline: "Velvet, crescent moons and late-90s spell-book energy.",
        description: "Burnout velvet, slip dresses, tarot prints and heavy silver. Softer than trad-goth, more mystical than grunge — the occult as aesthetic comfort.",
        origin: "London · Mexico City · Melbourne",
        roots: "Late-90s witch cinema, Stevie Nicks, mall-goth",
        tags: &["velvet", "celestial", "silver", "tarot", "slip dress"],
        references: &["Practical Magic (1998)", "The Craft (1996)", "Stevie Nicks"],
        palette: &["#3B1F3A", "#6B2D5C", "#C9A96E", "#1A1423"],
        related: &["nugaze", "neo-cybergoth", "witch-house"],
        curve: curve(14.0, 0.25, 78.0, 10.0, 56.0),
    },
    T {
        id: "office-siren",
        name: "Office Siren",
        domain: Fashion,
        genres: &["Corporate Y2K"],
        tagline: "Rimless glasses and pencil skirts — algorithm-certified.",
        description: "Early-2000s office wear reframed as power-dressing fantasy. Went from niche moodboard to fast-fashion product page in record time; now a case study in how fast a short-video aesthetic gets strip-mined.",
        origin: "Short-video platforms",
        roots: "2000s workplace cinema, Y2K minimal",
        tags: &["rimless glasses", "pencil skirt", "grey suiting", "y2k"],
        references: &["Early-2000s office dramas", "Fast-fashion capsule drops"],
        palette: &["#5C5C5C", "#A6A6A6", "#1B1B1B", "#E6E1DA"],
        related: &["frutiger-aero", "concrete-monastic"],
        curve: curve(8.0, 0.5, 70.0, 4.0, 90.0),
    },
    T {
        id: "blokecore",
        name: "Blokecore",
        domain: Fashion,
        genres: &["Terrace Culture", "Football Casual"],
        tagline: "Retro kits and Sambas, now in every mall.",
        description: "Vintage football shirts and terrace sneakers worn off-pitch. Authentic roots in British casual culture, but mass adoption flattened it into a uniform.",
        origin: "UK terraces → global",
        roots: "80s football casuals, 90s Britpop",
        tags: &["football shirt", "terrace", "retro kit", "sneakers"],
        references: &["90s home kits", "Terrace casual culture"],
        palette: &["#0B3D2E", "#E8E2D0", "#B22222", "#F2C230"],
        related: &["indie-sleaze", "run-club"],
        curve: curve(-6.0, 0.35, 75.0, 3.0, 86.0),
    },
    T {
        id: "soft-techwear",
        name: "Soft Techwear",
        domain: Fashion,
        genres: &["Post-Gorpcore", "Urban Utility"],
        tagline: "Technical fabrics without the tactical cosplay.",
        description: "Packable nylon, ripstop and merino cut in relaxed city shapes. Function stays, the military-black styling goes. Japanese outdoor labels lead; colour shifts to fog, moss and clay.",
        origin: "Tokyo · Seoul · Copenhagen",
        roots: "Gorpcore, Acronym-era techwear, Japanese outdoor brands",
        tags: &["nylon", "packable", "merino", "utility", "outdoor"],
        references: &["And Wander", "Goldwin", "Snow Peak Apparel", "ROA"],
        palette: &["#7A8471", "#C2B8A3", "#3D4A4F", "#E4E1D8"],
        related: &["hardgroove", "concrete-monastic"],
        curve: curve(18.0, 0.2, 80.0, 14.0, 58.0),
    },
    T {
        id: "patchwork-upcycle",
        name: "Deadstock Patchwork",
        domain: Fashion,
        genres: &["Upcycling", "Regenerative Design"],
        tagline: "One-of-one, stitched from the overflow.",
        description: "Garments built from deadstock rolls, quilts, tablecloths and thrift bales. Every piece is unrepeatable, which makes it immune to copy culture. Small ateliers and campus collectives drive it.",
        origin: "Jakarta · Lagos · Los Angeles",
        roots: "Quilting traditions, 70s hippie patchwork, thrift economies",
        tags: &["upcycled", "deadstock", "quilt", "one-of-one", "thrift"],
        references: &["Bode", "Marine Serre (regenerated line)", "Campus upcycle collectives"],
        palette: &["#C46A3C", "#E8C07D", "#4A6B5D", "#F4EDE1"],
        related: &["visible-mending", "batik-deconstructed", "funkot"],
        curve: curve(24.0, 0.2, 80.0, 18.0, 55.0),
    },
    T {
        id: "indie-sleaze",
        name: "Indie Sleaze Revival",
        domain: Fashion,
        genres: &["2007 Nightlife", "Party Photography"],
        tagline: "Flash photography, skinny scarves, last night's eyeliner.",
        description: "The messy late-2000s party aesthetic returns: American Apparel basics, studded belts, disposable-camera flash. Peaking now — the revival is being revived.",
        origin: "New York · London · Berlin",
        roots: "2006–2010 blog-era nightlife",
        tags: &["flash", "skinny", "party", "blog era", "electroclash"],
        references: &["The Cobrasnake", "Justice — † (2007)"],
        palette: &["#111111", "#F5F5F5", "#E6007E", "#FFD400"],
        related: &["hardgroove", "analog-revival", "blokecore"],
        curve: curve(6.0, 0.28, 80.0, 18.0, 58.0),
    },
    T {
        id: "batik-deconstructed",
        name: "Deconstructed Batik",
        domain: Fashion,
        genres: &["Neo-Heritage", "Indonesian Avant-Garde"],
        tagline: "Hand-drawn wax resist, cut like a Tokyo archive piece.",
        description: "Young Indonesian designers pull batik tulis out of ceremonial dress and into asymmetric shirts, raw hems and workwear. Heritage technique, zero nostalgia. Strongly local — the global press hasn't caught on.",
        origin: "Bandung · Yogyakarta · Jakarta",
        roots: "Javanese batik tulis, 90s Japanese deconstruction",
        tags: &["batik tulis", "wax resist", "asymmetric", "heritage", "indonesia"],
        references: &["Batik tulis ateliers of Pekalongan & Solo", "Jakarta independent labels"],
        palette: &["#5A3A22", "#1F2D3D", "#D9C3A0", "#8E2F1C"],
        related: &["patchwork-upcycle", "gabber-dangdut", "funkot"],
        curve: curve(31.0, 0.28, 74.0, 20.0, 60.0),
    },
    // ────────────────────────────── MUSIC ──────────────────────────────
    T {
        id: "nugaze",
        name: "Nu-Gaze",
        domain: Music,
        genres: &["Shoegaze", "Dream Pop", "Grungegaze"],
        tagline: "A generation discovered the fuzz pedal — and the floor.",
        description: "Walls of distortion over whispered vocals, recorded in bedrooms and spread through short clips. Heavier and more grunge-tinged than 90s shoegaze, with a strong DIY touring circuit.",
        origin: "Philadelphia · Bandung · Manchester",
        roots: "Creation Records shoegaze, 90s grunge, emo",
        tags: &["fuzz", "reverb", "wall of sound", "diy", "guitar"],
        references: &["Slowdive — Souvlaki (1993)", "My Bloody Valentine — Loveless (1991)", "Wisp", "Duster"],
        palette: &["#E7B7C8", "#5C6E91", "#1C1B29", "#F3E9EC"],
        related: &["slowcore", "whimsigoth", "xerox-zine"],
        curve: curve(26.0, 0.3, 85.0, 10.0, 100.0),
    },
    T {
        id: "ambient-jungle",
        name: "Ambient Jungle",
        domain: Music,
        genres: &["Atmospheric DnB", "Liquid Breaks"],
        tagline: "Amen breaks under a fog of pads.",
        description: "Rolling breakbeats at 160–170 BPM wrapped in ambient textures, field recordings and jazz chords. A headphone-first take on 90s intelligent drum & bass, driven by bedroom producers and small-run vinyl labels.",
        origin: "Bristol · Melbourne · Online",
        roots: "Good Looking Records, 90s 'intelligent' DnB",
        tags: &["breakbeat", "amen", "pads", "160bpm", "vinyl"],
        references: &["LTJ Bukem — Logical Progression (1996)", "Goldie — Timeless (1995)"],
        palette: &["#0F3B3A", "#6FB3A6", "#F0E6C8", "#16181D"],
        related: &["hardgroove", "concrete-monastic", "dungeon-synth"],
        curve: curve(22.0, 0.22, 82.0, 22.0, 50.0),
    },
    T {
        id: "hardgroove",
        name: "Hardgroove Techno",
        domain: Music,
        genres: &["Hypnotic Techno", "Loop Techno"],
        tagline: "Percussive, loopy, relentless — 90s warehouse physics.",
        description: "Fast, funky, percussion-led techno built on looped drum machines and minimal melody. A counter to big-room peak-time techno; thrives in small rooms with long sets.",
        origin: "Berlin · Tbilisi · Madrid",
        roots: "Jeff Mills, mid-90s Birmingham & Detroit loop techno",
        tags: &["909", "loops", "percussion", "warehouse", "long sets"],
        references: &["Jeff Mills — Waveform Transmission Vol. 1 (1992)", "Purpose Maker", "Ben Sims"],
        palette: &["#0A0A0A", "#D4FF3A", "#5B5B5B", "#EDEDED"],
        related: &["soft-techwear", "neo-cybergoth", "indie-sleaze"],
        curve: curve(12.0, 0.25, 84.0, 14.0, 60.0),
    },
    T {
        id: "dungeon-synth",
        name: "Dungeon Synth",
        domain: Music,
        genres: &["Dark Ambient", "Fantasy Lo-Fi"],
        tagline: "Cassette-only kingdoms.",
        description: "Lo-fi synthesizer music evoking castles, forests and imaginary medieval worlds. Emerged from 90s black-metal side projects; now a self-contained cassette economy with hand-drawn art and zero interest in being cool.",
        origin: "Bandcamp · Norway · US Midwest",
        roots: "90s black metal ambient side projects, 80s fantasy game soundtracks",
        tags: &["cassette", "synth", "fantasy", "lo-fi", "bandcamp"],
        references: &["Mortiis — Ånden som gjorde opprør (1994)", "Bandcamp dungeon synth tag"],
        palette: &["#2D3A2E", "#7D6B4F", "#C8B88A", "#121512"],
        related: &["ambient-jungle", "proof-of-hand", "witch-house"],
        curve: curve(30.0, 0.18, 70.0, 26.0, 40.0),
    },
    T {
        id: "slowcore",
        name: "Slowcore 2.0",
        domain: Music,
        genres: &["Slowcore", "Sadcore"],
        tagline: "Fewer notes. Longer silences.",
        description: "Glacial tempos, quiet guitars and deadpan vocals. Old records found new life through algorithmic rediscovery; new bands treat restraint as the most radical move left.",
        origin: "US Midwest · Tokyo · Bandung",
        roots: "Low, Codeine, Red House Painters",
        tags: &["slow", "quiet", "guitar", "melancholy", "space"],
        references: &["Low — I Could Live in Hope (1994)", "Codeine — Frigid Stars (1990)", "Duster — Stratosphere (1998)"],
        palette: &["#4A5560", "#A7B0B6", "#1D2126", "#E9ECEE"],
        related: &["nugaze", "midwest-emo", "listening-bars"],
        curve: curve(25.0, 0.2, 76.0, 20.0, 52.0),
    },
    T {
        id: "digicore",
        name: "Digicore / Hyperpop",
        domain: Music,
        genres: &["Hyperpop", "Digicore", "Glitch Pop"],
        tagline: "Discord-born, pitch-shifted, burned out.",
        description: "Maximalist, pitched-up, glitch-heavy pop made by online collectives. Defined an era of internet music; the core has dissolved into new micro-genres as the sound got absorbed by the charts.",
        origin: "Discord · SoundCloud",
        roots: "PC Music, nightcore, emo rap",
        tags: &["pitch-shift", "glitch", "discord", "soundcloud", "maximalist"],
        references: &["100 gecs — 1000 gecs (2019)", "Discord-born producer collectives"],
        palette: &["#FF5FD2", "#3DF5FF", "#FFFFFF", "#1A0033"],
        related: &["frutiger-aero", "neo-cybergoth", "jersey-club"],
        curve: curve(-14.0, 0.3, 90.0, 10.0, 48.0).fade(10.0, 1.6),
    },
    T {
        id: "jersey-club",
        name: "Jersey Club",
        domain: Music,
        genres: &["Club", "Bounce"],
        tagline: "Bed squeaks and triplet kicks, now on every pop single.",
        description: "Newark's rapid-fire club sound — chopped vocals, kick-drum triplets — went from local dance battles to major-label pop production. Respect the roots; the trend phase is over.",
        origin: "Newark, NJ",
        roots: "Baltimore club, Newark dance battles",
        tags: &["club", "kick triplets", "vocal chops", "dance"],
        references: &["DJ Sliink", "Newark dance crews"],
        palette: &["#FF3B30", "#111111", "#FFFFFF", "#FFCC00"],
        related: &["baile-experimental", "funkot", "digicore"],
        curve: curve(-4.0, 0.35, 80.0, 6.0, 82.0),
    },
    T {
        id: "funkot",
        name: "Funkot Mutations",
        domain: Music,
        genres: &["Funky Kota", "Indonesian Hardcore Dance"],
        tagline: "180 BPM of Jakarta club chaos, remixed by the global underground.",
        description: "Funkot — Jakarta's frantic, bass-heavy club music born in the city's nightspots — is being sampled, slowed, sped up and hybridised by experimental producers worldwide. Local scene first, export second.",
        origin: "Jakarta · Surabaya · Online",
        roots: "House dangdut, Jakarta 'diskotik' DJ culture, happy hardcore",
        tags: &["funkot", "180bpm", "jakarta", "bass", "club"],
        references: &["Jakarta Kota club DJs", "Bootleg mix VCD/MP3 culture"],
        palette: &["#FF2D55", "#00C2A8", "#FFE600", "#0B0B0B"],
        related: &["gabber-dangdut", "baile-experimental", "batik-deconstructed"],
        curve: curve(29.0, 0.26, 78.0, 22.0, 50.0),
    },
    T {
        id: "gabber-dangdut",
        name: "Dangdut Gabber",
        domain: Music,
        genres: &["Experimental Dangdut Koplo", "Gabber", "Noise"],
        tagline: "Kendang meets 909 at maximum distortion.",
        description: "Indonesian experimental acts fuse dangdut koplo rhythms, gabber kicks, traditional ritual and noise into ferocious live shows. Big at European experimental festivals, still raw at home.",
        origin: "Bali · Yogyakarta · Jakarta",
        roots: "Dangdut koplo, Dutch gabber, Javanese trance ritual",
        tags: &["kendang", "gabber", "noise", "ritual", "festival"],
        references: &["Gabber Modus Operandi", "Yes No Wave Music", "Senyawa"],
        palette: &["#E10600", "#111111", "#F2D600", "#F5F5F5"],
        related: &["funkot", "neo-cybergoth", "batik-deconstructed"],
        curve: curve(20.0, 0.22, 80.0, 18.0, 52.0),
    },
    T {
        id: "baile-experimental",
        name: "Experimental Baile Funk",
        domain: Music,
        genres: &["Funk Mandelão", "Bruxaria", "Baile Funk"],
        tagline: "Bass so distorted it becomes sculpture.",
        description: "São Paulo's mandelão and bruxaria strains push baile funk into blown-out, minimal, almost industrial territory. Club DJs from Berlin to Tokyo dig for the rawest edits.",
        origin: "São Paulo · Rio de Janeiro",
        roots: "Miami bass, Rio baile funk, Brazilian favela sound systems",
        tags: &["mandelão", "bruxaria", "distortion", "bass", "brazil"],
        references: &["São Paulo mandelão producers", "Bruxaria edits"],
        palette: &["#00A859", "#FFDF00", "#111111", "#FF4D2E"],
        related: &["funkot", "jersey-club", "gabber-dangdut"],
        curve: curve(19.0, 0.24, 82.0, 15.0, 58.0),
    },
    T {
        id: "midwest-emo",
        name: "Midwest Emo, Fifth Wave",
        domain: Music,
        genres: &["Twinkle Emo", "Math Rock"],
        tagline: "Open tunings, basement shows, group-chat lyrics.",
        description: "Twinkly tapped guitars and confessional lyrics, carried by a new generation of basement and house-show bands. Community over clout: shows booked via group chats, merch screen-printed by hand.",
        origin: "Chicago · Philadelphia · Jakarta · Manila",
        roots: "American Football, Cap'n Jazz, 2010s emo revival",
        tags: &["twinkle", "math rock", "basement", "house shows", "diy"],
        references: &["American Football — American Football (1999)", "Cap'n Jazz — Analphabetapolothology (1998)"],
        palette: &["#F28C38", "#2E4057", "#F7F1E3", "#6B8F71"],
        related: &["slowcore", "nugaze", "hardcore-revival"],
        curve: curve(27.0, 0.2, 74.0, 22.0, 48.0),
    },
    T {
        id: "amapiano",
        name: "Amapiano",
        domain: Music,
        genres: &["Amapiano", "Private School Piano"],
        tagline: "Log drums went global — the underground moved to the next mutation.",
        description: "South Africa's piano-led house with signature log-drum bass became a worldwide pop ingredient. The original scene keeps evolving; the trend layer is saturated.",
        origin: "Johannesburg · Pretoria",
        roots: "Kwaito, deep house, Bacardi",
        tags: &["log drum", "piano", "house", "south africa"],
        references: &["Kabza De Small", "DJ Maphorisa"],
        palette: &["#F2A900", "#0B6E4F", "#111111", "#F5F0E6"],
        related: &["baile-experimental", "jersey-club"],
        curve: curve(-10.0, 0.3, 82.0, 6.0, 84.0),
    },
    // ─────────────────────────────── ART ───────────────────────────────
    T {
        id: "xerox-zine",
        name: "Xerox Zine Culture",
        domain: Art,
        genres: &["Photocopy Art", "Risograph", "DIY Print"],
        tagline: "Ink on fingers, staples in the spine.",
        description: "Photocopied and riso-printed zines return as the anti-feed: finite, physical, uncopyable by scrolling. Zine fairs pack out; bands, designers and collectives publish instead of post.",
        origin: "Bandung · Berlin · Mexico City",
        roots: "70s punk fanzines, 90s riot grrrl zines",
        tags: &["riso", "photocopy", "zine fair", "print", "collage"],
        references: &["Sniffin' Glue (1976)", "Riot grrrl zines", "Risograph studios"],
        palette: &["#FF48B0", "#0078BF", "#FFE800", "#F7F5EF"],
        related: &["nugaze", "proof-of-hand", "hardcore-revival"],
        curve: curve(18.0, 0.2, 84.0, 17.0, 56.0),
    },
    T {
        id: "proof-of-hand",
        name: "Proof of Hand",
        domain: Art,
        genres: &["Anti-AI Craft", "Handmade", "Process Art"],
        tagline: "Imperfection as a watermark.",
        description: "Artists foreground the evidence of human making — sketches, wobble, process videos, physical originals — as a direct response to generative image floods. Craft becomes a statement of authorship.",
        origin: "Everywhere online · art schools",
        roots: "Arts & Crafts movement, outsider art, process art",
        tags: &["handmade", "process", "linocut", "sketchbook", "authorship"],
        references: &["Process-video culture", "Lino and woodcut revival"],
        palette: &["#E4DCCB", "#2F2A25", "#B23A2A", "#7C8B6F"],
        related: &["visible-mending", "xerox-zine", "dungeon-synth"],
        curve: curve(28.0, 0.3, 86.0, 8.0, 100.0),
    },
    T {
        id: "frutiger-aero",
        name: "Frutiger Aero Nostalgia",
        domain: Art,
        genres: &["Y2K Tech Optimism", "Skeuomorphism"],
        tagline: "Glossy bubbles, blue skies, a future that never came.",
        description: "Aqua gloss, translucent plastics, bubbles and grass-and-sky stock imagery from mid-2000s tech design. Started as an archival meme community; now a widely referenced aesthetic.",
        origin: "Online archives",
        roots: "2004–2013 OS and consumer-tech design",
        tags: &["aqua", "gloss", "bubbles", "translucent", "y2k"],
        references: &["Translucent iMac G3 (1998)", "Mid-2000s OS wallpapers"],
        palette: &["#3FA9F5", "#7ED957", "#FFFFFF", "#0D47A1"],
        related: &["digicore", "office-siren", "solarpunk"],
        curve: curve(4.0, 0.3, 80.0, 12.0, 64.0),
    },
    T {
        id: "solarpunk",
        name: "Solarpunk Visual Futures",
        domain: Art,
        genres: &["Speculative Design", "Eco-Futurism"],
        tagline: "Optimism as an act of resistance.",
        description: "Hopeful, ecological futures — green architecture, communal tech, art nouveau curves meeting solar glass. A deliberate counter to dystopian default imagery.",
        origin: "Online · Copenhagen · Singapore",
        roots: "Art Nouveau, 70s appropriate-technology movement",
        tags: &["eco", "future", "green", "communal", "optimism"],
        references: &["Becky Chambers — A Psalm for the Wild-Built (2021)"],
        palette: &["#5FA052", "#F2C14E", "#E8F1E4", "#2F4858"],
        related: &["frutiger-aero", "patchwork-upcycle"],
        curve: curve(32.0, 0.14, 70.0, 26.0, 50.0),
    },
    T {
        id: "brutalist-web",
        name: "Brutalist Web",
        domain: Art,
        genres: &["Anti-Design", "Raw HTML"],
        tagline: "Default fonts, hard borders, zero apologies.",
        description: "Websites and graphic design that expose structure — system fonts, visible grids, raw HTML energy. A rejection of template-polished UI, now creeping into brand identity work.",
        origin: "Design studios · indie web",
        roots: "Swiss style, early web, architectural brutalism",
        tags: &["anti-design", "grid", "mono", "raw", "indie web"],
        references: &["brutalistwebsites.com", "Indie web / personal-site revival"],
        palette: &["#FFFFFF", "#000000", "#0000FF", "#FF0000"],
        related: &["concrete-monastic", "xerox-zine"],
        curve: curve(10.0, 0.2, 76.0, 20.0, 50.0),
    },
    // ───────────────────────────── CULTURE ─────────────────────────────
    T {
        id: "dumbphone",
        name: "Dumbphone Era",
        domain: Culture,
        genres: &["Digital Minimalism", "Offline Clubs"],
        tagline: "Unreachable is the new exclusive.",
        description: "Minimal phones, phone-free events and offline social clubs. Being hard to reach becomes a status signal — and an aesthetic: chunky keypads, paper maps, printed tickets.",
        origin: "New York · London · Amsterdam",
        roots: "Digital minimalism, 2000s feature phones",
        tags: &["offline", "feature phone", "phone-free", "attention"],
        references: &["Light Phone II (2019)", "Nokia 3310 (2000)", "Offline clubs"],
        palette: &["#2B2B2B", "#E0DCCF", "#9AA59A", "#F25C05"],
        related: &["analog-revival", "concrete-monastic", "listening-bars"],
        curve: curve(24.0, 0.25, 90.0, 12.0, 100.0),
    },
    T {
        id: "run-club",
        name: "Run Club as Nightlife",
        domain: Culture,
        genres: &["Social Fitness"],
        tagline: "The new dating app has a pace chart — and a sponsor.",
        description: "Run clubs became the default social scene for a generation avoiding bars. Brand activations followed fast; the grassroots version still exists under the hype.",
        origin: "London · NYC · Jakarta",
        roots: "Running crews, sober-curious culture",
        tags: &["running", "social", "sober curious", "community"],
        references: &["Independent running crews"],
        palette: &["#FF5A1F", "#111111", "#F2F2F2", "#2D6CDF"],
        related: &["blokecore", "dumbphone"],
        curve: curve(2.0, 0.3, 78.0, 8.0, 80.0),
    },
    T {
        id: "analog-revival",
        name: "Analog Everything",
        domain: Culture,
        genres: &["Film Photography", "Cassette", "MiniDisc"],
        tagline: "Friction is a feature.",
        description: "Point-and-shoot film cameras, cassettes, MiniDisc, camcorders. Prices for 90s compacts spiked; labels press tapes again. The scarcity and imperfection are the point.",
        origin: "Global",
        roots: "80s–00s consumer electronics",
        tags: &["film", "cassette", "minidisc", "camcorder", "35mm"],
        references: &["Olympus µ[mju:]-II (1997)", "Sony MiniDisc Walkman"],
        palette: &["#D9822B", "#2E2E2E", "#EFE6D8", "#6E8B74"],
        related: &["dumbphone", "indie-sleaze", "xerox-zine"],
        curve: curve(2.0, 0.22, 82.0, 16.0, 58.0),
    },
    T {
        id: "listening-bars",
        name: "Listening Bars & Kissa Culture",
        domain: Culture,
        genres: &["Hi-Fi Culture", "Third Places"],
        tagline: "Shut up and listen — on very old speakers.",
        description: "Small bars built around a record collection and a serious sound system, inspired by Japan's jazz kissa. Conversation is quiet, the selector is the star, the phone stays in the pocket.",
        origin: "Tokyo · London · Jakarta · Bangkok",
        roots: "Japanese jazz kissa (1950s→), audiophile culture",
        tags: &["hi-fi", "vinyl", "kissa", "third place", "selector"],
        references: &["Japanese jazz kissa", "Vintage horn loudspeakers"],
        palette: &["#3A2618", "#C79A5B", "#0E0E0E", "#EFE3CF"],
        related: &["slowcore", "concrete-monastic", "dumbphone"],
        curve: curve(14.0, 0.18, 80.0, 22.0, 54.0),
    },
    // ──────────────────────────── SUBCULTURE ───────────────────────────
    T {
        id: "hardcore-revival",
        name: "Hardcore Revival",
        domain: Subculture,
        genres: &["Hardcore Punk", "Beatdown", "Skate Crossover"],
        tagline: "Stage-dives, two-steps and a very wide tent.",
        description: "Hardcore's new wave pulls in skaters, ravers and fashion kids without losing the pit. Melodic crossover bands open the door; the basement scene holds the line.",
        origin: "Baltimore · Bandung · Melbourne",
        roots: "80s DC hardcore, 90s youth crew, skate culture",
        tags: &["pit", "two-step", "skate", "diy", "hardcore"],
        references: &["Turnstile — Glow On (2021)", "Bad Brains — Bad Brains (1982)"],
        palette: &["#E3FF00", "#111111", "#FFFFFF", "#D62828"],
        related: &["midwest-emo", "xerox-zine", "nugaze"],
        curve: curve(10.0, 0.22, 84.0, 16.0, 56.0),
    },
    T {
        id: "neo-cybergoth",
        name: "Neo-Cybergoth",
        domain: Subculture,
        genres: &["Industrial", "Rave Goth", "EBM"],
        tagline: "Platforms, PVC and 140 BPM industrial.",
        description: "A new generation revives cybergoth with less neon and more chrome: industrial and EBM club nights, synthetic dreads, platform boots, mesh. Strongest in small queer-led club nights.",
        origin: "Berlin · Bangkok · Mexico City",
        roots: "90s cybergoth, EBM, industrial",
        tags: &["industrial", "ebm", "platforms", "pvc", "chrome"],
        references: &["EBM club nights", "Platform buckle boots"],
        palette: &["#B6FF00", "#0A0A0A", "#9E9E9E", "#7A00FF"],
        related: &["hardgroove", "whimsigoth", "witch-house"],
        curve: curve(30.0, 0.24, 72.0, 24.0, 44.0),
    },
    T {
        id: "witch-house",
        name: "Witch House Resurrection",
        domain: Subculture,
        genres: &["Witch House", "Drag", "Occult Electronic"],
        tagline: "Triangles, chopped vocals, fog machine on max.",
        description: "The 2010 micro-genre — slowed beats, occult symbols, unsearchable band names — is quietly reappearing in mixes and visual culture. Still barely measurable.",
        origin: "Online · Berlin · Moscow",
        roots: "Chopped & screwed, darkwave, 2010 blog era",
        tags: &["occult", "slowed", "triangles", "darkwave", "fog"],
        references: &["Salem — King Night (2010)", "Crystal Castles — Crystal Castles (2008)"],
        palette: &["#0A0A0A", "#E8E8E8", "#5A0F2E", "#3B3B3B"],
        related: &["neo-cybergoth", "whimsigoth", "dungeon-synth"],
        curve: curve(38.0, 0.25, 64.0, 24.0, 40.0),
    },
    T {
        id: "cottagecore",
        name: "Cottagecore",
        domain: Subculture,
        genres: &["Pastoral Romance"],
        tagline: "The meadow got crowded.",
        description: "Prairie dresses, bread baking and pastoral escapism peaked as a lockdown fantasy. The core community has scattered into gardening, craft and folk scenes.",
        origin: "Online",
        roots: "Pastoral romanticism, Laura Ashley prints",
        tags: &["prairie", "pastoral", "baking", "floral"],
        references: &["Prairie dresses", "Pastoral romance imagery"],
        palette: &["#F2E3C6", "#A3B18A", "#D4A5A5", "#5C4033"],
        related: &["visible-mending", "solarpunk", "whimsigoth"],
        curve: curve(-20.0, 0.3, 88.0, 6.0, 52.0).fade(0.0, 1.2),
    },
];

type C = (&'static str, CatalogKind, &'static str, Option<&'static str>, Option<u16>, &'static str, Option<PriceBand>);

use CatalogKind as K;
use PriceBand as P;

const CATALOG: &[(&str, &[C])] = &[
    ("concrete-monastic", &[
        ("cm-robe", K::Garment, "Undyed linen wrap robe", None, None, "Worn open over wide trousers; belt with rope, not leather.", Some(P::Mid)),
        ("cm-tabi", K::Garment, "Split-toe tabi boot", None, None, "The quiet signal of the initiated. Scuffed is better.", Some(P::Investment)),
        ("cm-paf", K::Label, "Post Archive Faction", Some("PAF"), None, "Seoul label with architectural, technical-yet-austere layering.", Some(P::Investment)),
        ("cm-lemaire", K::Label, "Lemaire", None, None, "Soft, ascetic tailoring; the reference for drape.", Some(P::Investment)),
    ]),
    ("visible-mending", &[
        ("vm-jacket", K::Garment, "Indigo chore jacket with sashiko patches", None, None, "Start with a thrifted one. Mend it yourself.", Some(P::Thrift)),
        ("vm-needle", K::Object, "Sashiko needle & thimble kit", None, None, "Long needle, thick thread, running stitch. One evening to learn.", Some(P::Thrift)),
        ("vm-book", K::Reading, "Make Thrift Mend", Some("Katrina Rodabaugh"), Some(2018), "Practical guide to repair as a wardrobe philosophy.", Some(P::Thrift)),
        ("vm-kapital", K::Label, "Kapital", None, None, "Okayama label turning boro into collectable statement pieces.", Some(P::Archive)),
    ]),
    ("whimsigoth", &[
        ("wg-velvet", K::Garment, "Burnout velvet slip dress", None, None, "Deep plum or forest green. Layer over a band tee.", Some(P::Thrift)),
        ("wg-pm", K::Film, "Practical Magic", Some("Griffin Dunne"), Some(1998), "The canonical moodboard: knitwear, apothecary jars, candles.", None),
        ("wg-craft", K::Film, "The Craft", Some("Andrew Fleming"), Some(1996), "Teen-witch uniform reference: chokers, plaid, black lipstick.", None),
    ]),
    ("office-siren", &[
        ("os-glasses", K::Object, "Rimless oval glasses", None, None, "The single object that defined the moment. Now everywhere.", Some(P::Mid)),
    ]),
    ("blokecore", &[
        ("bc-kit", K::Garment, "Vintage 90s home kit", None, None, "Obscure lower-league clubs only, if you must.", Some(P::Mid)),
    ]),
    ("soft-techwear", &[
        ("st-shirt", K::Garment, "Packable nylon overshirt", None, None, "Fog grey or moss. Wear open over merino.", Some(P::Mid)),
        ("st-andwander", K::Label, "And Wander", None, None, "Tokyo outdoor label with gallery-level colour sense.", Some(P::Investment)),
        ("st-goldwin", K::Label, "Goldwin", None, None, "Japanese technical outerwear, quietly engineered.", Some(P::Investment)),
    ]),
    ("patchwork-upcycle", &[
        ("pu-chore", K::Garment, "One-of-one quilt chore coat", None, None, "Cut from a vintage quilt. Each one different by definition.", Some(P::Mid)),
        ("pu-bode", K::Label, "Bode", Some("Emily Adams Bode"), None, "Menswear built from antique textiles and quilts.", Some(P::Investment)),
        ("pu-bale", K::Place, "Thrift bale markets", None, None, "Raw material: second-hand bale markets in Jakarta, Lagos, Nairobi.", Some(P::Thrift)),
    ]),
    ("indie-sleaze", &[
        ("is-cobra", K::Artist, "The Cobrasnake", Some("Mark Hunter"), None, "Party photographer whose flash shots defined the era.", None),
        ("is-justice", K::Record, "†", Some("Justice"), Some(2007), "The distorted French-touch soundtrack of every 2007 party.", None),
        ("is-camera", K::Object, "Compact digital camera with flash", None, None, "Early-2000s CCD compacts — overexposed is correct.", Some(P::Mid)),
    ]),
    ("batik-deconstructed", &[
        ("bd-shirt", K::Garment, "Asymmetric batik tulis shirt", None, None, "Hand-drawn wax resist on a raw-hem, off-centre cut.", Some(P::Mid)),
        ("bd-canting", K::Object, "Canting (wax pen)", None, None, "The tool behind batik tulis. Try a workshop in Yogyakarta or Solo.", Some(P::Thrift)),
        ("bd-pekalongan", K::Place, "Pekalongan batik ateliers", None, None, "Coastal batik centre with bold colour traditions.", None),
    ]),
    ("nugaze", &[
        ("ng-souvlaki", K::Record, "Souvlaki", Some("Slowdive"), Some(1993), "Reverb-soaked blueprint. Start here.", None),
        ("ng-loveless", K::Record, "Loveless", Some("My Bloody Valentine"), Some(1991), "The glide-guitar wall every new band chases.", None),
        ("ng-wisp", K::Artist, "Wisp", None, None, "Bedroom-to-stage artist emblematic of the short-clip shoegaze wave.", None),
        ("ng-fuzz", K::Object, "Fuzz pedal + reverb pedal", None, None, "Two boxes, one sound. Second-hand is fine.", Some(P::Mid)),
    ]),
    ("ambient-jungle", &[
        ("aj-lp", K::Record, "Logical Progression", Some("LTJ Bukem"), Some(1996), "Good Looking Records compilation — the atmospheric DnB bible.", None),
        ("aj-timeless", K::Record, "Timeless", Some("Goldie"), Some(1995), "Orchestral, epic jungle. The ambition benchmark.", None),
    ]),
    ("hardgroove", &[
        ("hg-wt", K::Record, "Waveform Transmission Vol. 1", Some("Jeff Mills"), Some(1992), "Relentless, loop-driven techno from the source.", None),
        ("hg-909", K::Object, "Drum machine with swing", None, None, "Hardgroove lives in percussion programming, not synth presets.", Some(P::Investment)),
    ]),
    ("dungeon-synth", &[
        ("ds-mortiis", K::Record, "Ånden som gjorde opprør", Some("Mortiis"), Some(1994), "Early dungeon synth landmark.", None),
        ("ds-tape", K::Object, "Hand-dubbed cassette with fold-out map", None, None, "The format IS the genre. Editions of 50.", Some(P::Thrift)),
    ]),
    ("slowcore", &[
        ("sc-low", K::Record, "I Could Live in Hope", Some("Low"), Some(1994), "Slowcore's foundational stillness.", None),
        ("sc-codeine", K::Record, "Frigid Stars", Some("Codeine"), Some(1990), "Heavy, slow, devastating.", None),
        ("sc-duster", K::Record, "Stratosphere", Some("Duster"), Some(1998), "Lo-fi space rock rediscovered by a new generation.", None),
    ]),
    ("digicore", &[
        ("dc-gecs", K::Record, "1000 gecs", Some("100 gecs"), Some(2019), "The maximalist landmark of the era.", None),
    ]),
    ("jersey-club", &[
        ("jc-sliink", K::Artist, "DJ Sliink", None, None, "Newark producer central to the sound's spread.", None),
    ]),
    ("funkot", &[
        ("fk-mix", K::Object, "Bootleg funkot mix files", None, None, "Hour-long nonstop mixes traded via MP3 and video uploads — the real archive.", Some(P::Thrift)),
        ("fk-kota", K::Place, "Jakarta Kota nightlife district", None, None, "Where funkot was forged in late-night DJ sets.", None),
    ]),
    ("gabber-dangdut", &[
        ("gd-gmo", K::Artist, "Gabber Modus Operandi", None, None, "Bali duo fusing gabber, dangdut koplo and ritual into ferocious live sets.", None),
        ("gd-senyawa", K::Artist, "Senyawa", None, None, "Yogyakarta duo building instruments and experimental sound from Javanese tradition.", None),
        ("gd-ynw", K::Label, "Yes No Wave Music", None, None, "Yogyakarta netlabel and collective, key to Indonesian experimental music.", None),
    ]),
    ("baile-experimental", &[
        ("be-edit", K::Object, "Mandelão club edits", None, None, "Short, blown-out edits shared between DJs — dig on Bandcamp and SoundCloud.", Some(P::Thrift)),
    ]),
    ("midwest-emo", &[
        ("me-af", K::Record, "American Football", Some("American Football"), Some(1999), "The twinkle-emo template.", None),
        ("me-capn", K::Record, "Analphabetapolothology", Some("Cap'n Jazz"), Some(1998), "Chaotic, foundational, endlessly referenced.", None),
        ("me-merch", K::Garment, "Hand screen-printed band tee", None, None, "Bought at the show, from the drummer.", Some(P::Thrift)),
    ]),
    ("amapiano", &[
        ("ap-kabza", K::Artist, "Kabza De Small", None, None, "Producer central to amapiano's rise.", None),
    ]),
    ("xerox-zine", &[
        ("xz-sg", K::Reading, "Sniffin' Glue", Some("Mark Perry"), Some(1976), "Punk fanzine that proved anyone can publish.", Some(P::Archive)),
        ("xz-riso", K::Object, "Risograph print session", None, None, "Book a riso studio: two colours, 100 copies, one afternoon.", Some(P::Thrift)),
        ("xz-collage", K::Artwork, "Photocopy collage spread", None, None, "Scissors, glue stick, copier contrast at max.", Some(P::Thrift)),
    ]),
    ("proof-of-hand", &[
        ("ph-lino", K::Artwork, "Linocut print edition", None, None, "Carved block, hand-pulled prints, every one slightly different.", Some(P::Mid)),
        ("ph-journal", K::Artwork, "Visible process journal", None, None, "Publish the sketches, not just the final piece.", Some(P::Thrift)),
    ]),
    ("frutiger-aero", &[
        ("fa-imac", K::Object, "Translucent iMac G3", Some("Apple"), Some(1998), "Candy-coloured translucent plastic — the hardware ancestor of the aesthetic.", Some(P::Archive)),
    ]),
    ("solarpunk", &[
        ("sp-psalm", K::Reading, "A Psalm for the Wild-Built", Some("Becky Chambers"), Some(2021), "Gentle, hopeful eco-future fiction.", Some(P::Thrift)),
    ]),
    ("brutalist-web", &[
        ("bw-site", K::Place, "brutalistwebsites.com", Some("Pascal Deville"), None, "The long-running index of raw, anti-polish websites.", None),
    ]),
    ("dumbphone", &[
        ("dp-light", K::Object, "Light Phone II", Some("Light"), Some(2019), "E-ink minimal phone designed to be used as little as possible.", Some(P::Investment)),
        ("dp-nokia", K::Object, "Nokia 3310", Some("Nokia"), Some(2000), "The indestructible original.", Some(P::Thrift)),
    ]),
    ("run-club", &[
        ("rc-shorts", K::Garment, "Split running shorts", None, None, "Go to the free community run, skip the brand activation.", Some(P::Mid)),
    ]),
    ("analog-revival", &[
        ("ar-mju", K::Object, "Olympus µ[mju:]-II", Some("Olympus"), Some(1997), "Cult 35mm compact; prices spiked — look for lesser-known alternatives.", Some(P::Archive)),
        ("ar-md", K::Object, "MiniDisc Walkman", Some("Sony"), None, "Record mixes, label discs by hand.", Some(P::Mid)),
    ]),
    ("listening-bars", &[
        ("lb-kissa", K::Place, "Jazz kissa", None, None, "Japanese listening cafés, some running since the 1950s. The original.", None),
        ("lb-horns", K::Object, "Vintage horn loudspeakers", None, None, "The sound-system centrepiece of the format.", Some(P::Archive)),
    ]),
    ("hardcore-revival", &[
        ("hc-glow", K::Record, "Glow On", Some("Turnstile"), Some(2021), "The crossover record that widened hardcore's tent.", None),
        ("hc-bb", K::Record, "Bad Brains", Some("Bad Brains"), Some(1982), "Foundational speed and spirit.", None),
        ("hc-tee", K::Garment, "Oversized show tee + beater shorts", None, None, "Built for the pit, not the feed.", Some(P::Thrift)),
    ]),
    ("neo-cybergoth", &[
        ("cg-boots", K::Garment, "Platform buckle boots", None, None, "Chunky, strapped, steel-tipped.", Some(P::Mid)),
        ("cg-mesh", K::Garment, "Chrome mesh top", None, None, "Swap the 90s neon for metallic and black.", Some(P::Thrift)),
    ]),
    ("witch-house", &[
        ("wh-salem", K::Record, "King Night", Some("Salem"), Some(2010), "Slowed, occult, blown-out — the genre's emblem.", None),
        ("wh-cc", K::Record, "Crystal Castles", Some("Crystal Castles"), Some(2008), "Chiptune-noise precursor energy.", None),
    ]),
    ("cottagecore", &[
        ("cc-prairie", K::Garment, "Prairie dress", None, None, "Already in every mall. Thrift a real vintage one or skip.", Some(P::Thrift)),
    ]),
];

struct S {
    id: &'static str,
    name: &'static str,
    manifesto: &'static str,
    cities: &'static [&'static str],
    trends: &'static [&'static str],
    palette: &'static [&'static str],
}

const SCENES: &[S] = &[
    S {
        id: "basement-romantics",
        name: "Basement Romantics",
        manifesto: "Fuzz pedals, velvet, photocopied lyrics and film-camera flash. Sad, loud, handmade, and allergic to clout.",
        cities: &["Bandung", "Philadelphia", "Manchester"],
        trends: &["nugaze", "slowcore", "whimsigoth", "xerox-zine", "analog-revival", "midwest-emo"],
        palette: &["#E7B7C8", "#3B1F3A", "#F7F5EF", "#1C1B29"],
    },
    S {
        id: "concrete-monastery",
        name: "Concrete Monastery",
        manifesto: "Undyed cloth, quiet rooms, hi-fi silence and phones in a drawer. Luxury is attention you don't give away.",
        cities: &["Seoul", "Kyoto", "Antwerp"],
        trends: &["concrete-monastic", "listening-bars", "dumbphone", "brutalist-web", "ambient-jungle"],
        palette: &["#D8D2C4", "#2B2A28", "#C79A5B", "#F2EFE8"],
    },
    S {
        id: "tropical-distortion",
        name: "Tropical Distortion",
        manifesto: "The Global South sets the tempo: funkot, mandelão and dangdut gabber at full clip, worn in hand-drawn batik and stitched deadstock.",
        cities: &["Jakarta", "Yogyakarta", "São Paulo", "Bali"],
        trends: &["funkot", "gabber-dangdut", "baile-experimental", "batik-deconstructed", "patchwork-upcycle"],
        palette: &["#FF2D55", "#F2D600", "#00A859", "#5A3A22"],
    },
    S {
        id: "warehouse-ritual",
        name: "Warehouse Ritual",
        manifesto: "Loops until sunrise. Technical layers, platform boots, no phones on the floor.",
        cities: &["Berlin", "Tbilisi", "Bangkok"],
        trends: &["hardgroove", "soft-techwear", "neo-cybergoth", "witch-house"],
        palette: &["#0A0A0A", "#D4FF3A", "#7A00FF", "#9E9E9E"],
    },
    S {
        id: "repair-society",
        name: "Repair Society",
        manifesto: "Mend it, print it, dub it, carve it. Everything handmade, nothing optimised.",
        cities: &["Portland", "Yogyakarta", "Tokyo"],
        trends: &["visible-mending", "proof-of-hand", "patchwork-upcycle", "dungeon-synth", "xerox-zine"],
        palette: &["#1E2A44", "#E4DCCB", "#B23A2A", "#7C8B6F"],
    },
    S {
        id: "dial-up-utopia",
        name: "Dial-Up Utopia",
        manifesto: "Glossy bubbles, pitch-shifted vocals and a future that already expired. Mostly sold out — study it, don't wear it.",
        cities: &["Online"],
        trends: &["frutiger-aero", "digicore", "office-siren", "solarpunk"],
        palette: &["#3FA9F5", "#FF5FD2", "#7ED957", "#FFFFFF"],
    },
];

/// Build the embedded curated dataset.
pub fn dataset() -> Dataset {
    let trends = TRENDS
        .iter()
        .map(|t| Trend {
            id: t.id.into(),
            name: t.name.into(),
            domain: t.domain,
            genres: v(t.genres),
            tagline: t.tagline.into(),
            description: t.description.into(),
            origin: t.origin.into(),
            roots: t.roots.into(),
            tags: v(t.tags),
            references: v(t.references),
            palette: v(t.palette),
            related: v(t.related),
            signals: t.curve.sample(t.id),
        })
        .collect();
    let catalog = CATALOG
        .iter()
        .flat_map(|(trend, items)| {
            items.iter().map(move |(id, kind, title, creator, year, note, price)| CatalogItem {
                id: (*id).into(),
                trend_id: (*trend).into(),
                kind: *kind,
                title: (*title).into(),
                creator: creator.map(Into::into),
                year: *year,
                note: (*note).into(),
                price: *price,
            })
        })
        .collect();
    let scenes = SCENES
        .iter()
        .map(|s| Scene {
            id: s.id.into(),
            name: s.name.into(),
            manifesto: s.manifesto.into(),
            cities: v(s.cities),
            trend_ids: v(s.trends),
            palette: v(s.palette),
        })
        .collect();
    Dataset {
        as_of: AS_OF,
        source: "Curated starter set. Editorial content hand-written; monthly signals are modelled lifecycle curves, not live measurements.".into(),
        trends,
        catalog,
        scenes,
    }
}
