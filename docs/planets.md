# Planets: Extended Edition

[Open the tour](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/1) · [Delta-v map](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/2/time/5000) · [Venus balloon](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/5/time/88000)

Use **Space** or the upper play button to run the film. The first minute
introduces the map. Twenty 64-second landing chapters, a 110-second balloon
flight and a 40-second flight log bring one pass to **24 minutes 50 seconds**.

Select any name on the map. Use **Observation** for archive imagery or
**Sunset** for a view of dusk. Try the [Martian sunset](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/7/time/50000),
[Venus stage separation](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/5/time/103000)
or [lunar ice plant](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/4/time/42500).
Pause and copy the URL to share that moment. The flight log at 24:10 contains
a miniature of Earth. Click it to zoom into another lap. To edit the deck, open
**Templates → Presentations** on your own board and search for **Planets**.

## Flight plan

Which worlds could supply a spacecraft with fuel? The survey starts in a
200 km Earth orbit, tests a lander at home, then follows a relay of robotic
vehicles out to Eris. Each scout surveys a candidate site before a crew or
refinery commits. Solid ground alone says nothing about whether a person
could survive there. The list takes the 20 largest solid worlds by estimated
volume-equivalent diameter after excluding Venus from landings. Venus gets a
separate atmospheric flight. The giants have no comparable solid surface.

The discs on the map share one scale. Read the two numbers under each name
from left to right. **In** adds departure from the previous parking orbit and
capture into the next. **Up** is an ideal climb to a 200 km orbit. Venus
starts its climb at 50 km. Each horizon is the straight-line distance from
1.7 m above a smooth sphere, except for the balloon. Relief, haze and refraction
can change what an observer actually sees.

| Start | World | Diameter km | In km/s | Up km/s | Horizon km |
| --- | --- | ---: | ---: | ---: | ---: |
| 01:00 | Earth | 12742 | 0.00 | 8.03 | 4.65 |
| 02:04 | Moon | 3475 | 3.94 | 1.77 | 2.43 |
| 03:08 | Venus | 12104 | 4.67 | 7.38 | 780 at altitude |
| 04:58 | Mercury | 4879 | 9.53 | 3.12 | 2.88 |
| 06:02 | Mars | 6779 | 16.93 | 3.66 | 3.39 |
| 07:06 | Callisto | 4821 | 7.31 | 1.79 | 2.86 |
| 08:10 | Ganymede | 5262 | 2.11 | 2.01 | 2.99 |
| 09:14 | Europa | 3122 | 2.16 | 1.52 | 2.30 |
| 10:18 | Io | 3643 | 2.54 | 1.90 | 2.49 |
| 11:22 | Rhea | 1527 | 9.18 | 0.50 | 1.61 |
| 12:26 | Titan | 5150 | 2.28 | 1.94 | 2.96 |
| 13:30 | Iapetus | 1469 | 1.73 | 0.45 | 1.58 |
| 14:34 | Titania | 1578 | 2.63 | 0.59 | 1.64 |
| 15:38 | Oberon | 1523 | 0.48 | 0.58 | 1.61 |
| 16:42 | Triton | 2705 | 2.38 | 1.10 | 2.14 |
| 17:46 | Pluto | 2377 | 1.69 | 0.92 | 2.01 |
| 18:50 | Charon | 1212 | 0.46 | 0.47 | 1.44 |
| 19:54 | Haumea | 1596 | 0.38 | 0.64 | 1.65 |
| 20:58 | Makemake | 1428 | 0.40 | 0.56 | 1.56 |
| 22:02 | Gonggong | 1230 | 0.57 | 0.49 | 1.45 |
| 23:06 | Eris | 2326 | 0.53 | 1.05 | 1.99 |

The model totals **71.9 km/s** between parking orbits, **80.9 km/s** for
powered descents and ascents and **977.7 years** of coasting. Totals use
unrounded values. There is no return leg from Eris. This is an energy
comparison across generations. It cannot establish launch windows or
the feasibility of flying one ship through every encounter.

## Light and weather

- The [WGSL shader](../crates/editor/src/catalog/planets/optics/atmosphere.wgsl) computes cloud opacity, sky colour, limb scattering and solar limb darkening. Each world caches 512 samples of each curve.
- [Mean orbital distance](../crates/editor/src/catalog/planets/mission.rs) sets the angular radius of the Sun and inverse-square incident flux. Moons share their parent’s solar distance. Exposure compresses the brightness range.
- Earth, Venus and Titan have independently drifting cloud fields. Two currents shear with latitude. Seeking restores the same weather. Archive stills appear in the Observation cuts, the Venus radar comparison and the Mars sunset comparison.
- Mars has a dusty sky with sparse wisps at a model altitude of 80 km, inspired by [Curiosity observations](https://science.nasa.gov/resource/curiosity-captures-drifting-clouds-on-dec-12-2021/). Their opacity stays below 10%. The Moon has no cloud layer or visible atmospheric rim. Pluto and Triton have faint haze. Worlds with negligible visible scattering, including [Mercury](https://science.nasa.gov/mercury/facts/), have a dark sky. Optical weights and winds are illustrative.

### Rotation

- Each visible point samples a longitude and latitude on the near hemisphere. The surface rotates under a fixed light. Clouds drift on a separate shell above the surface.
- Earth and Mars use oblate shapes derived from the [JPL equatorial and mean radii](https://ssd.jpl.nasa.gov/planets/phys_par.html). Haumea uses a triaxial ellipsoid. The other bodies use spheres at their mean radii.
- Fourteen worlds use [spacecraft maps and NASA textures](flight-images.md#rotating-globe-maps). Captions distinguish partial maps, simulated cloud decks, Earth’s mapped coastlines and illustrated surfaces.
- Haumea, Makemake, Gonggong and Eris lack resolved global surface maps. Their colours and brightness are illustrative. No individual craters are inferred from the distant observations.

## How to read the simulation

The bar above the film shows playback time within the chapter. The three
instruments along the bottom show the model at the selected instant. You
can pause, rewind or open a shared link to inspect the same readings.

| Instrument | What it measures |
| --- | --- |
| Mission elapsed | Earth days and hours, minutes and seconds since the first Earth checkout. Includes previous coasts, one day per stop for local operations including ten minutes for ascent, the four-day Venus circuit and the time to fill each return vehicle. |
| Trip / total | Elapsed time on the incoming transfer alongside the full scheduled coast time. Both values use Earth days or Julian years of 365.25 days for long trips. The clock stops at arrival. |
| Mass / propellant | Mass in kg of the active vehicle including remaining propellant. H2 is hydrogen, CO is carbon monoxide and O2 is the oxidizer, oxygen. S2/3 means the second of three stages is active. |

**Follow the handoffs.** During coast the tug carries the capture stages
after the departure burn. At arrival the readout switches to the scout
with its terminal braking supply, or directly to the ascent stack on Venus.
At touchdown a separate return stack on the right takes over. Its mass increases as
the tanks fill, falls during firing and steps down when a spent stage
detaches. The final dry stage stays with the payload. This is a relay
with hardware already in place. The displayed mass excludes the refinery,
airship, prior stages, cargo deliveries and any other vehicle.

- **Transfer.** The white arrow points along the path of flight. The solid
  turquoise trail marks the completed arc. The dashed line leads to the
  diamond where the craft meets the moving orange target. Orbital distances
  share a scale within each plot. Body markers and the foreground tug on
  the cover are enlarged for visibility. Each transfer runs for nine seconds on
  screen, regardless of the coast time printed beside it.
- **Observation.** Each stop includes a [credited archive image](flight-images.md).
  The set includes enhanced colour, mosaics and a radar reconstruction.
  Hubble resolves the outer four systems as points. The rotating globes
  and close terrain are visual models.
- **Spin.** Earth's orange orbiter and globe run at 900 times real time.
  The other globes show three quarters of a rotation in 3.5 seconds.
  The displayed hours give the physical spin period. Haumea uses an
  ellipsoidal silhouette and its ring is shown at a radius of 2,287 km.
- **Zoom and radar.** The camera moves through successively smaller fields
  to a 600 m patch. The synthetic radar uses slope, height and speckle.
  A rotating beam crosses 50 m range rings. The horizon view uses the same
  relief, a level pad 24 m ahead and an eye height of 1.7 m. The parent
  planet's apparent diameter on a moon is approximately twice the arcsine
  of its radius divided by orbital distance. The observing direction, sky,
  lighting and geological detail are illustrative. Magellan measured the radar
  echoes over Maxwell Montes. The landing sites are hypothetical.
- **Landing.** Read the orange height pointer against the tape on the right.
  Short ticks mark one metre and long ticks mark four. The six-metre
  demonstrator brakes from 4 m/s at 16 m above the pad to rest in eight
  seconds. Height is 0.25 times the square of seconds remaining. Thrust
  per unit mass is local gravity plus 0.5 m/s². The pad lights turn from
  amber to turquoise at touchdown.
- **Attitude.** The fixed amber sight shows the direction of the nose.
  Blue represents sky and brown represents ground. During a vertical
  descent the nose still points up. As the return vehicle pitches over
  during ascent, the white horizon approaches the sight.
- **Staging.** Read the engine gauges from the bottom up. The amber outline
  marks the active stage and the flame indicates firing. Green segments
  show its remaining propellant. Grey rows are waiting and empty rows
  represent depleted stages. **Plan** gives the total ascent velocity
  budget. The pitch, separation distances, plume and camera path illustrate
  the sequence. They do not predict an actual trajectory.
- **Sunset.** In the telephoto view the solar diameter is twice the arcsine
  of 695,700 km divided by mean orbital distance. Exposure, colour, relief
  and speed are illustrative. Expect a dark sky on airless bodies, diffuse
  light on Titan and Venus and a blue halo on Mars. Compare the model
  with [Curiosity's Gale crater photograph](https://science.nasa.gov/resource/sunset-at-mars-gale-crater-curiosity/)
  and [NASA's atmospheric simulations](https://www.nasa.gov/solar-system/nasa-scientist-simulates-sunsets-on-other-worlds/).
  The sunset is a cutaway. It adds no wait for local dusk.

### Delta-v and propellant

The [calculation code and input table](../crates/editor/src/catalog/planets/mission.rs)
use kilometres, seconds and gravitational parameters μ. At radius R in km,
gravity is 1000 μ/R² in m/s². The geometric horizon at height h is
√(2Rh + h²). For a [Hohmann transfer](https://orbital-mechanics.space/orbital-maneuvers/hohmann-transfer/)
between radii r₁ and r₂, the semimajor axis a is their average. The coast
takes π√(a³/μ). At each end, compare the transfer speed √(μ(2/r − 1/a))
with the circular speed √(μ/r). The animation solves Kepler's equation
for each sample, so the spacecraft moves faster near periapsis.

For different planetary systems the transfer orbits the Sun. Between moons
of the same planet it orbits their parent. At a moon on an interplanetary
leg, the model takes the planet-relative hyperbolic speed at the moon and
subtracts the moon's circular speed. This assumes a tangential encounter.
For a destination with excess speed v∞ and parking speed v, the capture
burn is √(v∞² + 2v²) − v. Departure reverses the calculation. The surface
leg starts from rest on a transfer ellipse and circularizes at its high end.

These estimates assume instantaneous burns, circular coplanar orbits and
compatible directions. They omit drag, rotation assistance, steering losses,
launch windows, waiting time, aerobraking and gravity assists. The simplification
is especially large at retrograde Triton, in the Pluto–Charon binary and on
the inclined, eccentric routes to Gonggong and Eris. A small number there
does not imply an easy encounter. An actual trajectory study would need
dated [Horizons ephemerides](https://ssd.jpl.nasa.gov/horizons/).

The [flight model](../crates/editor/src/catalog/planets/flight.rs) works backwards
from a 1,000 kg payload using the [rocket equation](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/mass-ratios/).
For n equal velocity increments, R = exp(Δv / (n × 0.00980665 × Isp)).
If dry hardware accounts for 10% of each stage, its wet mass excluding
everything above it is the mass above times (R − 1) / (1 − 0.1R).
Propellant flows at a constant rate from 10% to 94% of each stage interval.
The remaining time allows for cutoff, separation and ignition. The tug
uses hydrogen and oxygen at 450 s with at most 4 km/s per capture stage.
The terminal scout uses the same specific impulse and reaches 1,000 kg
at touchdown. Earlier braking and entry hardware are outside this model.

| Return vehicle | Stages | Assumed Isp, seconds | Added loss allowance, km/s |
| --- | ---: | ---: | ---: |
| Earth | 3 | 410 | 1.45 |
| Venus | 3 | 260 | 1.20 |
| Mars | 2 | 450 | 0.50 |
| Titan | 1 | 450 | 0.60 |
| Other surfaces | 1 | 450 | 0.15 |

The map shows ideal delta-v. The ascent model adds the losses above.

- **Stage count** — divide the ascent budget into the fewest equal burns that each stay within 4 km/s and an ignition-to-cutoff mass ratio of 3.25. These are design assumptions. [NASA’s Mars ascent concept](https://science.nasa.gov/mission/mars-sample-return/mars-ascent-vehicle/) also uses two stages, with a different payload and solid motors.
- **Tank volume** — divide each propellant mass by its liquid density. Use [70.79 kg/m³ for hydrogen and 1,141 for oxygen](https://ntrs.nasa.gov/api/citations/19890010752/downloads/19890010752.pdf#page=631) and assume 790 for carbon monoxide. Add 20% for packaging.
- **Shape** — size each tank for a cylinder four diameters long, at least as wide as the payload. Add 1.1 diameters for engines and adapters. A one-tonne payload gets a 1.6 m wide, 2.4 m long fairing. Dimensions scale with the cube root of payload mass.
- **Camera** — the pad uses the scout scale until the vehicle fills the frame. The Venus cradle uses the airship scale. Ascent tracks the remaining stages after separation.
- **Limits** — this estimates dimensions and mass. It does not solve engine thrust, structural loads or atmospheric trajectories.

### Making fuel at a stop

**Resources** tracks processed feedstock, delivered propellant and total tank mass. The chapter caption gives the stock mission plan.

```mermaid
flowchart TD
    Start[Ascent propellant required] --> Site{Supply at site}
    Site -->|Earth or Venus| Plant[Process water or CO₂]
    Site -->|Ice| Limit[Limit water by site allocation and seven days of power]
    Limit --> Plant
    Plant --> Short{Shortfall?}
    Short -->|Yes| Depot[Deliver missing propellant before arrival]
    Site -->|No approved extraction| Depot
    Short -->|No| Ready[Full ascent tanks]
    Depot --> Ready
```

**Illustrative recovered water per sortie** — 450 kg on the Moon, 350 kg on Mercury, 1,200 kg on Mars, 300 kg on Titan and Triton, and 900 kg at other approved ice sites. These are mission allocations, not measured reserves. Earth water and Venus CO₂ have no supply cap in this scenario.

| Source | Processing model |
| --- | --- |
| Earth water or recovered ice | For each 9 kg of purified water, electrolysis yields 1 kg hydrogen and 8 kg oxygen. The tanks take 1 kg hydrogen and 6 kg oxygen. The remaining 2 kg oxygen goes to storage. Allow 8 kWh/kg for water or 10 kWh/kg including ice extraction. |
| Venus atmosphere | Allow 6 kWh per kg of filtered CO₂. Both products go into the ascent tanks. |
| Waiting depot | On Europa, Io, Haumea, Makemake, Gonggong and Eris, transfer 1,000 kg per hour with no local extraction. |

The stock plant supplies 100 kW. Allow feedstock mass × energy per kg ÷ plant power in hours, plus one hour per tonne of delivered propellant. The model omits ore grade, downtime, losses, cryogenic
boil-off and the cost of building and resupplying depots. [NASA's lunar water
assessment](https://ntrs.nasa.gov/citations/20230005189) describes the
extraction, purification and storage systems that would be needed.

## Venus without a landing

[South polar pass](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/5/time/21000) · [Mountain radar](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/5/time/30000) · [Four-day circuit](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/5/time/68000)

At about [467 °C and 93 Earth atmospheres](https://science.nasa.gov/venus/facts/),
the surface would demand a radically different ship. The spacecraft descends
through the clouds and unfurls a balloon around **50 km**. NASA's
[HAVOC study](https://ntrs.nasa.gov/citations/20160006580) informed the
deployment and acid protection. The air mixture and propellant plant below
are design choices for this tour.

1. **Float.** The envelope holds 79% nitrogen and 21% oxygen by volume.
   Use [96.5% CO₂ and 3.5% nitrogen outside](https://nssdc.gsfc.nasa.gov/planetary/factsheet/venusfact.html).
   At equal temperature and pressure, net lift in kg/m³ is the difference
   in molar masses times pressure divided by the gas constant and temperature.
   At 1 bar it falls from 0.544 at 323 K to 0.512 at 343 K. These are assumed
   operating points. Sulfuric acid droplets motivate a fluoropolymer skin,
   mist removal and isolated cooling. Long-term durability is unverified.
2. **Drift.** A westward circuit at 52° N in four Earth days requires about
   68.3 m/s relative to the ground. The surface turns about 5.9° in that
   time. The [four-day cloud-top period](https://science.nasa.gov/wp-content/uploads/2023/10/advents-venus-orbiter-aerobot-and-dropsonde.pdf)
   applies near 70 km. At our altitude the route is hypothetical. [Akatsuki
   observations](https://pmc.ncbi.nlm.nih.gov/articles/PMC5990972/) describe
   lower-cloud winds and their variability. The track does not predict
   latitude control or imply that refuelling takes four days.
3. **Refuel.** Split 2 CO₂ into 2 CO and O₂. The amber gauge tracks carbon
   monoxide and the blue gauge tracks oxygen. [MOXIE](https://pds.nasa.gov/ds-view/pds/viewContext.jsp?identifier=urn%3Anasa%3Apds%3Acontext%3Ainstrument%3Amars2020.moxie&version=1.2)
   demonstrated CO₂ electrolysis on Mars. [Subscale engine experiments](https://ntrs.nasa.gov/citations/19910014990)
   demonstrated CO/O₂ combustion. Neither demonstration qualifies an airborne
   Venus refinery. With the staging assumptions above, a full load requires
   35.8 t CO and 20.5 t oxygen. Processing takes about 141 Earth days.
4. **Expand and release.** The suspended vehicle reaches 63.55 t. With a
   12 t allowance for the detachable rig, a 2.4 to 1 prolate envelope grows
   from 73 m to 115 m long. Its volume is π × length × diameter² / 6.
   At full lift it contains about 149 t of air, separate from the propellant.
   Net lift already accounts for this gas. Sourcing that air, feeding the
   cells during production, controlling temperature and safely releasing
   the vehicle remain engineering challenges. The animation shows the
   balloon clearing the ascent path before ignition.

The two eyes in the polar animation depict one evolving state of the
[Venus Express south polar vortex](https://www.esa.int/ESA_Multimedia/Images/2006/06/Infrared_views_of_south_polar_double-vortex).
The radar scene moves north to [Maxwell Montes](https://www.hou.usra.edu/meetings/vexag2021/pdf/8048.pdf).
[Lead sulfide or bismuth sulfide frost](https://doi.org/10.1016/j.icarus.2003.11.023)
could help explain the radar-bright summits. The chemical identity of the
“snow” is uncertain. Radar brightness alone cannot establish elemental lead.

## Measurements and further reading

- JPL supplies [planet sizes and spin](https://ssd.jpl.nasa.gov/planets/phys_par.html),
  [gravitational parameters](https://ssd.jpl.nasa.gov/astro_par.html),
  [reference orbits](https://ssd.jpl.nasa.gov/planets/approx_pos.html),
  [satellite sizes and masses](https://ssd.jpl.nasa.gov/sats/phys_par/) and
  [mean satellite elements](https://ssd.jpl.nasa.gov/sats/elem/).
  The Earth mask uses [public-domain Natural Earth land polygons](https://www.naturalearthdata.com/about/terms-of-use/).
  The [mask generator](../crates/editor/src/catalog/planets/optics/coast.py) pins the source revision.
- For inner-system feedstocks see [lunar ice](https://science.nasa.gov/moon/moon-water-and-ices/),
  [Mercury's cold traps](https://science.nasa.gov/mercury/facts/) and the
  [Martian ice map](https://science.nasa.gov/resource/swim-map-shows-subsurface-water-ice-on-mars/).
- Compare [the Galilean moons](https://science.nasa.gov/science-research/jupiters-moons-family-portrait/),
  [Europa](https://science.nasa.gov/jupiter/jupiter-moons/europa/europa-facts/),
  [Ganymede](https://science.nasa.gov/jupiter/jupiter-moons/ganymede/facts/),
  [Callisto](https://science.nasa.gov/jupiter/jupiter-moons/callisto/facts/),
  [Rhea](https://science.nasa.gov/saturn/moons/rhea/), [Titan](https://science.nasa.gov/saturn/moons/titan/facts/),
  [Iapetus](https://science.nasa.gov/saturn/moons/iapetus/),
  [Uranian ice spectra](https://arxiv.org/abs/0704.1525) and
  [Triton](https://science.nasa.gov/resource/ocean-worlds-triton/).
- [Pluto](https://science.nasa.gov/dwarf-planets/pluto/facts/) and
  [Charon](https://science.nasa.gov/dwarf-planets/pluto/moons/charon/) have spacecraft observations.
  More distant surfaces rely on spectra, light curves and occultations.
  See [Haumea's shape and ring](https://arxiv.org/abs/2006.03113),
  [Makemake's preliminary satellite orbit](https://arxiv.org/abs/2509.05880),
  [Eris's radius](https://www.nature.com/articles/nature10550) and [spin](https://arxiv.org/abs/2211.07987).
  [Gonggong's estimated diameter](https://doi.org/10.1016/j.icarus.2019.03.013)
  of 1,230 ± 50 km overlaps Charon's. Its assumed 44.81-hour spin and the
  adopted Makemake mass are provisional.
