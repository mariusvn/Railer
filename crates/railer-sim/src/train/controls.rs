/// What the driver does, applied to every vehicle of the train.
#[derive(Clone, Copy, Debug, Default)]
pub struct DriverControls {
    /// From -1, full electric brake, to 1, full traction.
    pub power: f64,
    pub brake: BrakeHandle,
    pub reverser: Reverser,
    pub pantograph_raised: bool,
    pub line_breaker_closed: bool,
}

/// Raises or lowers the pressure of the brake pipe for as long as it is held in a position.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BrakeHandle {
    #[default]
    Release,
    Hold,
    Apply,
    Emergency,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Reverser {
    /// Along the path.
    Forward,
    #[default]
    Neutral,
    Reverse,
}
