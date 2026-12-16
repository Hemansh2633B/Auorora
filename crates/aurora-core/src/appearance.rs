//! Stable profile keys for the first-party landscape collection. No file access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landscape {
    Polar,
    Alpine,
    Ember,
}
impl Landscape {
    pub const ALL: [Self; 3] = [Self::Polar, Self::Alpine, Self::Ember];
    pub fn key(self) -> &'static str {
        match self {
            Self::Polar => "polar",
            Self::Alpine => "alpine",
            Self::Ember => "ember",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Polar => "Polar Lights",
            Self::Alpine => "Alpine Lake",
            Self::Ember => "Ember Ridge",
        }
    }
    pub fn named(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scene| scene.key() == value)
    }
}
