//! Which rendering profile the situation asks for, and the smooth passage from one to the next.

use std::time::Duration;

use super::Renderer;
use super::profile::{ActiveProfile, PROFILE_VALUES, RenderingProfile};

/// Seconds to cover about two thirds of a change. Slow, since the night comes while driving.
const BLEND_SECONDS: f64 = 4.0;

impl Renderer {
    /// Loads the profile of the situation when the situation changes. One chosen by hand stays until
    /// then.
    // shortcut: the rain profile is only chosen by hand, choose it here once there is weather.
    pub fn choose_profile(&mut self, is_cab_view: bool, is_night: bool) {
        let name = match (is_night, is_cab_view) {
            (true, _) => "night",
            (false, true) => "cab",
            (false, false) => "outside",
        };
        if name == self.automatic_profile {
            return;
        }
        self.automatic_profile = name;
        match ActiveProfile::load(name) {
            Ok(profile) => {
                self.blended_profile = Some(self.shown_profile());
                self.profile = profile;
            }
            Err(error) => log::error!("previous rendering profile kept: {error:#}"),
        }
    }

    /// What the window shows. The values changed by hand are shown at once.
    pub(super) fn shown_profile(&self) -> RenderingProfile {
        self.blended_profile.unwrap_or(self.profile.values)
    }

    /// To be called once before a frame of the window.
    pub(super) fn advance_profile(&mut self, elapsed: Duration) {
        self.blended_profile = self
            .blended_profile
            .and_then(|shown| blend_profile(&shown, &self.profile.values, elapsed));
    }
}

/// The values one frame after `shown`, on the way to `target`. Nothing once they are reached.
fn blend_profile(
    shown: &RenderingProfile,
    target: &RenderingProfile,
    elapsed: Duration,
) -> Option<RenderingProfile> {
    let remaining = (-elapsed.as_secs_f64() / BLEND_SECONDS).exp();
    let mut blended = *target;
    let mut is_reached = true;
    for value in &PROFILE_VALUES {
        let goal = value.get(*target);
        let offset = (value.get(*shown) - goal) * remaining;
        if offset.abs() > value.step * 0.1 {
            is_reached = false;
            // Refused only beyond the limits, by a rounding error: the target is then kept.
            let _ = value.set(&mut blended, goal + offset);
        }
    }
    (!is_reached).then_some(blended)
}

#[cfg(test)]
mod tests {
    use railer_sim::format::parse;

    use super::*;

    #[test]
    fn every_profile_is_valid_and_reached() {
        let [outside, cab, night, rain] = [
            include_str!("../../../../content/rendering/profiles/outside.ron"),
            include_str!("../../../../content/rendering/profiles/cab.ron"),
            include_str!("../../../../content/rendering/profiles/night.ron"),
            include_str!("../../../../content/rendering/profiles/rain.ron"),
        ]
        .map(|text| parse::<RenderingProfile>(text).unwrap());

        for target in [cab, night, rain] {
            let first = blend_profile(&outside, &target, Duration::from_millis(16)).unwrap();
            let shadows = |profile: RenderingProfile| profile.local_exposure().shadows;
            let (start, end) = (shadows(outside), shadows(target));
            assert!((start.min(end)..=start.max(end)).contains(&shadows(first)));
            assert!((shadows(first) - start).abs() < 0.01);
            assert!(blend_profile(&first, &target, Duration::from_secs(60)).is_none());
        }
    }
}
