//! Gradients are ordinary fragment programs. Only an exact match for our
//! generated source can re-enter the visual editor. Hand edits always win.
use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Across,
    Down,
    Diagonal,
    Radial,
}

#[cfg_attr(not(target_arch = "wasm32"), derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    pub from: u32,
    pub to: u32,
    #[serde(default)]
    pub direction: Direction,
}

impl Default for Gradient {
    fn default() -> Self {
        Self {
            from: 0xff5346d7,
            to: 0xff28cfbc,
            direction: Direction::Across,
        }
    }
}

impl Gradient {
    pub fn shader(self) -> String {
        let t = match self.direction {
            Direction::Across => "uv.x",
            Direction::Down => "1.0 - uv.y",
            Direction::Diagonal => "(uv.x + 1.0 - uv.y) * 0.5",
            Direction::Radial => "min(1.0, 2.0 * length(uv.x - 0.5, uv.y - 0.5))",
        };
        let channel = |i: usize| {
            let a = self.from.to_be_bytes()[i];
            let b = self.to.to_be_bytes()[i];
            format!("mix({a}.0, {b}.0, t) / 255.0")
        };
        format!(
            "float t = {t};\nreturn vec4(\n  {},\n  {},\n  {},\n  {}\n);",
            channel(1),
            channel(2),
            channel(3),
            channel(0)
        )
    }

    pub fn source(self) -> String {
        format!(
            "# gradient {:?} {:08X} {:08X}\n{}",
            self.direction,
            self.from,
            self.to,
            self.shader()
        )
    }

    pub fn read(source: &str) -> Option<Self> {
        let mut words = source
            .lines()
            .next()?
            .strip_prefix("# gradient ")?
            .split_whitespace();
        let direction = match words.next()? {
            "Across" => Direction::Across,
            "Down" => Direction::Down,
            "Diagonal" => Direction::Diagonal,
            "Radial" => Direction::Radial,
            _ => return None,
        };
        let from = u32::from_str_radix(words.next()?, 16).ok()?;
        let to = u32::from_str_radix(words.next()?, 16).ok()?;
        let ramp = Self {
            from,
            to,
            direction,
        };
        (ramp.source() == source).then_some(ramp)
    }
}
