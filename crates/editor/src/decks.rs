//! Deck order and layout are independent. A slide's nearest enclosing slide
//! in the same path is its parent, even after reordering.
use crate::catalog::story_key;
use e6_scene::{Aabb, Element, ElementId, Point, PortalScene, PresentationPlayback, Size};
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Right,
    Below,
    Inside,
    Here,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Start with a blank 16:9 slide at a world-space top left, or in the current view.
    Create {
        name: Option<String>,
        origin: Option<Point>,
    },
    /// Add to the presentation containing this slide. Origin overrides automatic positioning.
    Add {
        slide: ElementId,
        placement: Placement,
        origin: Option<Point>,
    },
    Rename {
        slide: ElementId,
        name: String,
    },
    Title {
        slide: ElementId,
        name: String,
    },
    /// Place the deck, or just this slide and its descendants, at a new world-space top left.
    Move {
        slide: ElementId,
        origin: Point,
        #[serde(default)]
        whole: bool,
    },
    Layer {
        slide: ElementId,
        id: ElementId,
        index: usize,
    },
    Reorder {
        slide: ElementId,
        index: usize,
    },
    Infinite {
        slide: ElementId,
        enabled: bool,
    },
    Playback {
        slide: ElementId,
        settings: PresentationPlayback,
    },
    Attach {
        slide: ElementId,
        frame: ElementId,
    },
    Detach {
        slide: ElementId,
    },
    Center {
        slide: ElementId,
    },
    Fit {
        slide: ElementId,
    },
}

#[derive(Serialize, Debug)]
pub struct Deck {
    pub key: String,
    pub name: String,
    pub slides: Vec<ElementId>,
    pub bounds: Aabb,
    pub infinite: bool,
    pub custom: bool,
    pub playback: PresentationPlayback,
}

/// Initial settings for paths saved before presentation playback was authored.
pub fn legacy_playback(key: &str) -> PresentationPlayback {
    let mut settings = PresentationPlayback::default();
    if key.starts_with("story:art:") {
        settings.portal_center = Point::new(0.5, 0.5);
        settings.portal_scale = 0.4;
        settings.portal_scene = PortalScene::Immersive;
        settings.continuous = true;
    } else if key.starts_with("story:ultra:") {
        settings.portal_center = Point::new(0.744, 281.5 / 562.5);
        settings.portal_scale = 0.4;
        settings.portal_scene = PortalScene::Nested;
    } else if key.starts_with("story:planets:") {
        settings.caption_space = true;
    }
    settings
}

pub fn decks(frames: &[Element], metadata: impl Fn(&str) -> (String, bool)) -> Vec<Deck> {
    let mut list = Vec::<Deck>::new();
    let mut seen = std::collections::BTreeMap::new();
    for frame in frames {
        let Some(key) = story_key(frame) else {
            continue;
        };
        let i = *seen.entry(key.clone()).or_insert_with(|| {
            let (mut name, infinite) = metadata(&key);
            if name.is_empty() {
                name = if frame.text.trim().is_empty() {
                    format!("Presentation {}", list.len() + 1)
                } else {
                    frame.text.clone()
                };
            }
            list.push(Deck {
                playback: legacy_playback(&key),
                key,
                name,
                infinite,
                custom: frame.diagram.presentation.is_some(),
                bounds: frame.bounds,
                slides: vec![],
            });
            list.len() - 1
        });
        let deck = &mut list[i];
        deck.slides.push(frame.id);
        if let Some(settings) = frame.diagram.playback {
            deck.playback = settings;
        }
        deck.bounds = deck.bounds.union(frame.bounds);
    }
    list
}

pub fn place(
    parent: Aabb,
    placement: Placement,
    other: &[Aabb],
    center: Point,
    origin: Option<Point>,
) -> Result<Aabb, String> {
    let Size {
        width: w,
        height: h,
    } = parent.size();
    let at = |x: f32, y: f32, k: f32| {
        Aabb::from_min_size(
            Point::new(parent.min.x + x * w, parent.min.y + y * h),
            Size::new(w * k, h * k),
        )
    };
    if let Some(origin) = origin {
        let k = if matches!(placement, Placement::Inside) {
            0.4
        } else {
            1.
        };
        let b = Aabb::from_min_size(origin, Size::new(w * k, h * k));
        if matches!(placement, Placement::Inside) && !crate::catalog::inside(parent, b) {
            return Err("Place the entire child inside its parent".into());
        }
        return Ok(b);
    }
    match placement {
        Placement::Here => Ok(Aabb::from_min_size(
            Point::new(center.x - w * 0.5, center.y - h * 0.5),
            parent.size(),
        )),
        Placement::Inside => [
            (0.54, 0.3),
            (0.06, 0.3),
            (0.54, 0.06),
            (0.06, 0.06),
            (0.54, 0.54),
            (0.06, 0.54),
        ]
        .into_iter()
        .map(|(x, y)| at(x, y, 0.4))
        .find(|b| {
            !other
                .iter()
                .any(|f| crate::catalog::inside(parent, *f) && f.intersects(*b))
        })
        .ok_or_else(|| "Move the existing inset slides to make room".into()),
        _ => (1..=other.len() + 1)
            .map(|i| {
                let d = i as f32 * 1.1;
                if matches!(placement, Placement::Right) {
                    at(d, 0., 1.)
                } else {
                    at(0., d, 1.)
                }
            })
            .find(|b| {
                !other
                    .iter()
                    .any(|f| f.intersects(*b) && !crate::catalog::inside(*f, parent))
            })
            .ok_or_else(|| "Choose a clear area for this slide".into()),
    }
}
