use std::fmt;
pub mod source_state;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Cross,
    Circle,
    Square,
    Triangle,
    L1,
    R1,
    L2,
    R2,
    Create,
    Options,
    L3,
    R3,
    Up,
    Down,
    Left,
    Right,
    Ps,
    Touchpad,
}

impl Button {
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "a" | "cross" => Some(Self::Cross),
            "b" | "circle" => Some(Self::Circle),
            "x" | "square" => Some(Self::Square),
            "y" | "triangle" => Some(Self::Triangle),
            "l" | "l1" => Some(Self::L1),
            "r" | "r1" => Some(Self::R1),
            "zl" | "l2" => Some(Self::L2),
            "zr" | "r2" => Some(Self::R2),
            "minus" | "create" | "share" => Some(Self::Create),
            "plus" | "options" | "start" => Some(Self::Options),
            "l3" => Some(Self::L3),
            "r3" => Some(Self::R3),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "ps" | "home" => Some(Self::Ps),
            "touchpad" | "touchpadclick" => Some(Self::Touchpad),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Cross => "Cross",
            Self::Circle => "Circle",
            Self::Square => "Square",
            Self::Triangle => "Triangle",
            Self::L1 => "L1",
            Self::R1 => "R1",
            Self::L2 => "L2",
            Self::R2 => "R2",
            Self::Create => "Create",
            Self::Options => "Options",
            Self::L3 => "L3",
            Self::R3 => "R3",
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Ps => "PS",
            Self::Touchpad => "Touchpad",
        }
    }
}

impl fmt::Display for Button {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// A pad's sticks (0 left or up, 128 at rest, 255 right or down) and triggers (0 released).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub left: (u8, u8),
    pub right: (u8, u8),
    pub l2: u8,
    pub r2: u8,
}

impl Default for Axes {
    fn default() -> Self {
        Self {
            left: (128, 128),
            right: (128, 128),
            l2: 0,
            r2: 0,
        }
    }
}

/// What a title asks of the pads: the two motors (0 off, 255 full) and the light bar's colour
/// (None: the pad's own).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub large_motor: u8,
    pub small_motor: u8,
    pub light_bar: Option<[u8; 3]>,
}

/// A pad's motion sensors, in the pad's own frame (a DualSense's or DualShock 4's, as its
/// reports and SDL give it): acceleration in G, gravity included, and turn rate in radians a
/// second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub acceleration: [f32; 3],
    pub angular_velocity: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A pad's motion sensors gave a new reading.
    Motion {
        device: String,
        motion: Motion,
    },
    /// A pad's sticks or triggers moved.
    Axes {
        device: String,
        axes: Axes,
    },
    Connected {
        device: String,
    },
    Disconnected {
        device: String,
    },
    Button {
        device: String,
        button: Button,
        pressed: bool,
    },
}
