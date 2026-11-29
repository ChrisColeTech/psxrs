use std::fmt;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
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
