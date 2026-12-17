# Planets: Extended Edition

[Open the tour](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/1) · [Delta-v map](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/2/time/5000) · [Venus balloon](https://e6qu.github.io/e6paint/?demo=1#demo/planets/iris/slide/5/time/88000)

Use **Space** or the upper play button to run the film. The first minute
introduces the map. Twenty 56-second landing chapters, a 100-second balloon
flight and a 40-second flight log bring one pass to **22 minutes**.

Select any name on the map. Use the cue menu to jump to radar, descent or ascent.
Pause and copy the URL to share that moment. The flight log at 21:20 contains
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
| 01:56 | Moon | 3475 | 3.94 | 1.77 | 2.43 |
| 02:52 | Venus | 12104 | 4.67 | 7.38 | 780 at altitude |
| 04:32 | Mercury | 4879 | 9.53 | 3.12 | 2.88 |
| 05:28 | Mars | 6779 | 16.93 | 3.66 | 3.39 |
| 06:24 | Callisto | 4821 | 7.31 | 1.79 | 2.86 |
| 07:20 | Ganymede | 5262 | 2.11 | 2.01 | 2.99 |
| 08:16 | Europa | 3122 | 2.16 | 1.52 | 2.30 |
| 09:12 | Io | 3643 | 2.54 | 1.90 | 2.49 |
| 10:08 | Rhea | 1527 | 9.18 | 0.50 | 1.61 |
| 11:04 | Titan | 5150 | 2.28 | 1.94 | 2.96 |
| 12:00 | Iapetus | 1469 | 1.73 | 0.45 | 1.58 |
| 12:56 | Titania | 1578 | 2.63 | 0.59 | 1.64 |
| 13:52 | Oberon | 1523 | 0.48 | 0.58 | 1.61 |
| 14:48 | Triton | 2705 | 2.38 | 1.10 | 2.14 |
| 15:44 | Pluto | 2377 | 1.69 | 0.92 | 2.01 |
| 16:40 | Charon | 1212 | 0.46 | 0.47 | 1.44 |
| 17:36 | Haumea | 1596 | 0.38 | 0.64 | 1.65 |
| 18:32 | Makemake | 1428 | 0.40 | 0.56 | 1.56 |
| 19:28 | Gonggong | 1230 | 0.57 | 0.49 | 1.45 |
| 20:24 | Eris | 2326 | 0.53 | 1.05 | 1.99 |

The model totals **71.9 km/s** between parking orbits, **80.9 km/s** for
powered descents and ascents and **977.7 years** of coasting. Totals use
unrounded values. There is no return leg from Eris. This is an energy
comparison across generations. It cannot establish launch windows or
the feasibility of flying one ship through every encounter.

## How to read the simulation

- **Transfer.** The white vehicle follows a half ellipse. The orange target
  moves on the destination circle. Distances share a scale within each plot.
  Dots and line widths are symbols. Each transfer runs for nine seconds on
  screen, regardless of the coast time printed beside it.
- **Spin.** Earth's orange orbiter and globe run at 900 times real time.
  The other globes show three quarters of a rotation in nine seconds.
  The displayed hours give the physical spin period. Haumea uses an
  ellipsoidal silhouette and its ring is shown at a radius of 2,287 km.
- **Zoom and radar.** The camera moves through successively smaller fields
  to a 600 m patch. The synthetic radar uses slope, height and speckle.
  A rotating beam crosses 50 m range rings. The horizon view uses the same
  relief, a level pad 24 m ahead and an eye height of 1.7 m. The parent
  planet's apparent diameter on a moon is approximately twice the arcsine
  of its radius divided by orbital distance. The observing direction, sky,
  lighting and geological detail are illustrative. No radar or terrain image
  here is a measured site survey.
- **Landing and ascent.** Each tick marks four metres. The six-metre
  demonstrator brakes from 4 m/s at 16 m above the pad to rest in eight
  seconds. Height is 0.25 times the square of seconds remaining. Takeoff
  reverses that motion. Thrust per unit mass is local gravity plus 0.5 m/s².
  These are terminal segments. The film omits entry, the pitch programme,
  staging and most of the climb to orbital speed.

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

The [ideal rocket equation](https://www.nasa.gov/aeronautics/aeronautics-stem/bga/ideal-rocket-equation/)
gives tonnes of propellant per tonne at burnout as exp(Δv / (0.00980665 Isp)) − 1
with Δv in km/s. The landers use 450 s as a hydrogen/oxygen comparison.
A refinery would need to extract and purify ice, split it, liquefy both
products and keep them cold. [NASA's lunar water assessment](https://ntrs.nasa.gov/citations/20230005189)
describes the systems involved. Pre-position tankers and power plants,
measure yield before departure and carry reserves where water is inaccessible
or drilling risks contamination. The diagram does not assume all sites can
refuel the ship. Tanker deliveries and depot construction have separate costs.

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
   Venus refinery. A 260 s assumed specific impulse and 1 t burnout mass
   give 10.9 t CO and 6.2 t oxygen for the ideal climb.
4. **Expand and release.** With 3 t allowed for the detachable rig, the
   spherical envelope grows from 24.1 m to 42.0 m in diameter. At full lift
   it contains another 41.7 t of air, separate from propellant. Net lift
   already accounts for this gas. Sourcing the initial air, separating more
   nitrogen, delivering power, cooling tanks and staging the ascent remain
   unsolved engineering requirements. The twelve-metre vehicle drops clear
   before ignition. Its release path is illustrative.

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
