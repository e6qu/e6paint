//! Archive plates are shown at their native aspect ratios. The simulation
//! never uses a photo as a texture. Source URLs and pins are in docs/flight-images.md.
pub(super) struct Observation {
    pub bytes: &'static [u8],
    pub instrument: &'static str,
    pub detail: &'static str,
    pub reference: &'static str,
}

pub(super) fn observation(name: &str) -> Option<Observation> {
    let (bytes, instrument, detail, reference): (&[u8], _, _, _) = match name {
        "Earth" => (
            include_bytes!("photos/Earth.jpg"),
            "Galileo",
            "Look for the curl of cloud over the southern ocean.",
            "NASA / PIA00114",
        ),
        "Moon" => (
            include_bytes!("photos/Moon.jpg"),
            "Galileo mosaic",
            "Eighteen frames trace the boundary between the lunar highlands and dark lava plains.",
            "NASA / PIA00128",
        ),
        "Venus" => (
            include_bytes!("photos/Venus.jpg"),
            "Magellan radar",
            "Radar penetrates the cloud deck. This colour rendering combines surface measurements.",
            "NASA / PIA00271",
        ),
        "Mercury" => (
            include_bytes!("photos/Mercury.jpg"),
            "MESSENGER",
            "Two views of one hemisphere. Enhanced colour on the right reveals differences in the rocks.",
            "NASA / PIA11406",
        ),
        "Mars" => (
            include_bytes!("photos/Mars.jpg"),
            "Viking mosaic",
            "Follow the dark scar of Valles Marineris across the rust-coloured surface.",
            "NASA / PIA00407",
        ),
        "Callisto" => (
            include_bytes!("photos/Callisto.jpg"),
            "Galileo",
            "Bright impacts punch through the darker surface. Which material lies beneath?",
            "NASA / PIA03456",
        ),
        "Ganymede" => (
            include_bytes!("photos/Ganymede.jpg"),
            "Galileo",
            "Compare the ancient dark regions with the brighter terrain between them.",
            "NASA / PIA00706",
        ),
        "Europa" => (
            include_bytes!("photos/Europa.jpg"),
            "Galileo mosaic",
            "The bands cross one another. Each intersection preserves an order of events.",
            "NASA / PIA19048",
        ),
        "Io" => (
            include_bytes!("photos/Io.jpg"),
            "Galileo",
            "The large red ring surrounds Pele. Volcanic fallout colours the plains.",
            "NASA / PIA00583",
        ),
        "Rhea" => (
            include_bytes!("photos/Rhea.jpg"),
            "Cassini",
            "Sunlight skims a heavily cratered hemisphere of Saturn’s icy moon.",
            "NASA / PIA06578",
        ),
        "Titan" => (
            include_bytes!("photos/Titan.jpg"),
            "Cassini",
            "The surface disappears beneath high haze. Visible light cannot trace the lakes.",
            "NASA / PIA06081",
        ),
        "Iapetus" => (
            include_bytes!("photos/Iapetus.jpg"),
            "Cassini",
            "The equatorial ridge rises above older impact scars. Pick a flatter site.",
            "NASA / PIA08372",
        ),
        "Titania" => (
            include_bytes!("photos/Titania.jpg"),
            "Voyager 2",
            "The southern hemisphere shows signs of faulting as well as impacts.",
            "NASA / PIA00036",
        ),
        "Oberon" => (
            include_bytes!("photos/Oberon.jpg"),
            "Voyager 2",
            "Pale ejecta rays fan out from dark floored craters.",
            "NASA / PIA00034",
        ),
        "Triton" => (
            include_bytes!("photos/Triton.jpg"),
            "Voyager 2 mosaic",
            "Look for dark streaks across the pale southern cap in this colour mosaic.",
            "NASA / PIA00317",
        ),
        "Pluto" => (
            include_bytes!("photos/Pluto.jpg"),
            "New Horizons",
            "Enhanced colour separates the bright heart from older red terrain.",
            "NASA / PIA19952",
        ),
        "Charon" => (
            include_bytes!("photos/Charon.jpg"),
            "New Horizons",
            "Enhanced colour brings out the red polar cap. Trace the fracture belt below it.",
            "NASA / PIA19968",
        ),
        "Haumea" => (
            include_bytes!("photos/Haumea.jpg"),
            "Hubble",
            "The two faint points are moons. The shape in the next view comes from an occultation.",
            "NASA / ESA",
        ),
        "Makemake" => (
            include_bytes!("photos/Makemake.jpg"),
            "Hubble",
            "The arrow marks the faint moon MK 2. Its orbit helps estimate the mass of Makemake.",
            "NASA / ESA",
        ),
        "Gonggong" => (
            include_bytes!("photos/Gonggong.jpg"),
            "Hubble",
            "Look for Xiangliu changing position around the brighter point in these exposures.",
            "NASA / ESA",
        ),
        "Eris" => (
            include_bytes!("photos/Eris.jpg"),
            "Hubble",
            "The annotated orbit marks Dysnomia. The terrain in the next view remains unresolved.",
            "NASA / ESA",
        ),
        "Maxwell" => (
            include_bytes!("photos/Maxwell.jpg"),
            "Magellan radar",
            "Bright ridges surround Cleopatra crater. The dark gaps are missing radar coverage.",
            "NASA / PIA00149",
        ),
        "Gale" => (
            include_bytes!("photos/Gale.jpg"),
            "Curiosity",
            "Fine dust scatters blue light forward around the setting Sun in Gale crater.",
            "NASA / PIA19400",
        ),
        _ => return None,
    };
    Some(Observation {
        bytes,
        instrument,
        detail,
        reference,
    })
}

pub(super) fn at(name: &str, ms: u32) -> Option<Observation> {
    match (name, ms) {
        ("Venus", 27000..36000) => observation("Maxwell"),
        ("Mars", 49000..52000) => observation("Gale"),
        (_, 9000..14500) => observation(name),
        _ => None,
    }
}
