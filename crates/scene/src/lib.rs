//! Scene model: elements, geometry, camera, spatial index.
//! Stroke curves retain freehand samples or four editable cubic points. Outline effects share a local alpha field.
//! An explicit empty path retains editing bounds and has no painted coverage.
//! A path stores one normalized exterior and any interior rings per connected component.
//! Project records track generated geometry and task timings. Shape pivots use local fractions.
//!
//! Pure core: no IO, no logging, no threads, no `panic!`. Errors are `Option`/`Result`
//! values returned to the caller.

pub mod appearance;
pub mod camera;
pub mod demo;
pub mod diagram;
pub use diagram::{
    Anchor, Diagram, Family, FillStyle, Form, LabelPosition, Pattern, PortalScene,
    PresentationPlayback, Route, Side, StrokeCurve, TextAlign, Tip, Typography,
};
pub mod element;
pub mod geom;
pub mod index;
pub mod paint;
pub mod project;

pub use camera::{Camera, MAX_ZOOM, MIN_ZOOM};
pub use demo::{demo_board, torture_board, welcome_board};
pub use element::{CameraStep, Easing, Element, ElementId, ElementKind, ImageAsset, ResizeOrigin};
pub use geom::{Aabb, Point, Size};
pub use index::{NaiveIndex, SpatialIndex};
