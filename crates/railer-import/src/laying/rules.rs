//! What a realistic track respects. Lengths in metres, cant in millimetres, speeds in km/h.

/// Cant that balances the centrifugal force, for 1.5 m between rail heads: 1500 / (9.81 x 3.6²).
const EQUILIBRIUM_FACTOR: f64 = 11.8;
/// SNCF practice for mixed traffic: 70 % of the equilibrium, 160 mm at most.
const EQUILIBRIUM_SHARE: f64 = 0.7;
const MAXIMUM_CANT: f64 = 160.0;
/// Below this equilibrium, curves have no cant.
const NEGLIGIBLE_CANT: f64 = 30.0;
const CANT_ROUNDING: f64 = 5.0;
pub(super) const MAXIMUM_CANT_DEFICIENCY: f64 = 150.0;
/// Steepest ramp accepted when a transition is too short, in mm/m.
pub(super) const MAXIMUM_CANT_RAMP: f64 = 2.5;
/// Usual limits of EN 13803: 50 mm/s for the cant and 55 mm/s for its deficiency.
const CANT_RATE: f64 = 50.0;
const DEFICIENCY_RATE: f64 = 55.0;
const SHORTEST_TRANSITION: f64 = 5.0;
/// Limit of the French main lines, in per mille.
pub(super) const MAXIMUM_GRADIENT: f64 = 35.0;
const SMALLEST_VERTICAL_RADIUS: f64 = 2000.0;
pub(super) const SMALLEST_RADIUS: f64 = 120.0;

/// Shape of a switch.
#[derive(Clone, Copy, Debug)]
pub struct Turnout {
    /// Of the crossing angle.
    pub tangent: f64,
    /// Of the diverging track, when the stem is straight.
    pub radius: f64,
    /// Of the trains that leave by the diverging track.
    pub speed: f64,
}

/// SNCF tangents. The radii are estimated: 460 and 1000 m explain the official lengths (82 and
/// 130 m) of crossovers between tracks 3.7 m apart, the others give the same cant deficiency.
pub const TURNOUTS: [Turnout; 5] = [
    Turnout {
        tangent: 0.13,
        radius: 150.0,
        speed: 30.0,
    },
    Turnout {
        tangent: 0.11,
        radius: 245.0,
        speed: 40.0,
    },
    Turnout {
        tangent: 0.085,
        radius: 460.0,
        speed: 60.0,
    },
    Turnout {
        tangent: 0.05,
        radius: 1000.0,
        speed: 90.0,
    },
    Turnout {
        tangent: 0.0336,
        radius: 2200.0,
        speed: 130.0,
    },
];

impl Turnout {
    pub(super) fn arc_length(&self) -> f64 {
        self.radius * self.tangent
    }
}

/// Positive to the right, like curvatures.
pub(super) fn equilibrium_cant(speed: f64, curvature: f64) -> f64 {
    EQUILIBRIUM_FACTOR * speed * speed * curvature
}

pub(super) fn planned_cant(speed: f64, curvature: f64) -> f64 {
    let equilibrium = equilibrium_cant(speed, curvature);
    if equilibrium.abs() < NEGLIGIBLE_CANT {
        return 0.0;
    }
    let cant = (EQUILIBRIUM_SHARE * equilibrium.abs()).min(MAXIMUM_CANT);
    (cant / CANT_ROUNDING).round() * CANT_ROUNDING * equilibrium.signum()
}

/// Length of the clothoid between two curvatures, 0 when none is needed.
pub(super) fn transition_length(start_curvature: f64, end_curvature: f64, speed: f64) -> f64 {
    let cant_change =
        (planned_cant(speed, end_curvature) - planned_cant(speed, start_curvature)).abs();
    let deficiency_change =
        (equilibrium_cant(speed, end_curvature - start_curvature).abs() - cant_change).max(0.0);
    let metres_per_second = speed / 3.6;
    let length =
        (cant_change / CANT_RATE).max(deficiency_change / DEFICIENCY_RATE) * metres_per_second;
    if length < SHORTEST_TRANSITION {
        0.0
    } else {
        length
    }
}

/// Usual limit of EN 13803: 0.35 V².
pub(super) fn vertical_radius(speed: f64) -> f64 {
    (0.35 * speed * speed).max(SMALLEST_VERTICAL_RADIUS)
}

/// Shortens transitions until they take at most `share` of each span. The transition `i` is
/// centred on the joint between the spans `i` and `i + 1`.
pub(super) fn shorten_to_fit(transitions: &mut [f64], spans: &[f64], share: f64) {
    let mut factors = vec![1.0_f64; transitions.len()];
    for (index, span) in spans.iter().enumerate() {
        let neighbours = index.saturating_sub(1)..(index + 1).min(transitions.len());
        let used = transitions[neighbours.clone()].iter().sum::<f64>() / 2.0;
        if used > share * span {
            for factor in &mut factors[neighbours] {
                *factor = factor.min(share * span / used);
            }
        }
    }
    for (transition, factor) in transitions.iter_mut().zip(factors) {
        *transition *= factor;
    }
}
