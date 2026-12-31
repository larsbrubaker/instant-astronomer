//! Turns the view to a search target when it is picked.
//!
//! The flight starts once per pick. A drag cancels it, and while the phone's
//! sensors aim the view there is none: the user turns the phone, guided by
//! [`super::target_finder`].

use std::time::Duration;

use nalgebra::{Matrix3, Rotation3, UnitQuaternion};
use web_time::Instant;

use crate::math::{horizontal_to_cartesian, HorizontalCoords};

const FLIGHT: Duration = Duration::from_millis(900);

#[derive(Default)]
pub(super) struct FlyTo {
    /// Name of the target last seen, so each pick starts one flight.
    target: Option<String>,
    /// Where and when the flight under way began.
    flight: Option<(UnitQuaternion<f64>, Instant)>,
}

impl FlyTo {
    /// Leave the view where it is.
    pub(super) fn cancel(&mut self) {
        self.flight = None;
    }

    /// The view for this frame, or `None` when no flight is under way.
    /// `target` is the current pick and where it is in the sky; `calibration`
    /// is the compass offset the painter applies after `view`.
    pub(super) fn step(
        &mut self,
        target: Option<(String, HorizontalCoords)>,
        view: UnitQuaternion<f64>,
        calibration: UnitQuaternion<f64>,
        sensors_aim: bool,
        now: Instant,
    ) -> Option<UnitQuaternion<f64>> {
        let Some((name, at)) = target else {
            *self = Self::default();
            return None;
        };
        if self.target.as_ref() != Some(&name) {
            self.target = Some(name);
            self.flight = Some((view, now));
        }
        if sensors_aim {
            self.flight = None;
        }
        let (start, began) = self.flight?;

        let goal = look_at(at) * calibration.inverse();
        let t = now.duration_since(began).as_secs_f64() / FLIGHT.as_secs_f64();
        if t >= 1.0 {
            self.flight = None;
            return Some(goal);
        }
        let eased = t * t * (3.0 - 2.0 * t);
        // `None` for exactly opposite views, which have no shortest way round.
        Some(start.try_slerp(&goal, eased, 1e-9).unwrap_or(goal))
    }
}

/// The world→view rotation that centres `at` with the horizon level.
fn look_at(at: HorizontalCoords) -> UnitQuaternion<f64> {
    let forward = horizontal_to_cartesian(at);
    // From the azimuth, so it holds at the zenith too.
    let right = nalgebra::Vector3::new(at.az.cos(), 0.0, -at.az.sin());
    let up = forward.cross(&right);
    let rows = Matrix3::from_rows(&[right.transpose(), up.transpose(), forward.transpose()]);
    UnitQuaternion::from_rotation_matrix(&Rotation3::from_matrix_unchecked(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::Vector3;

    fn pick(name: &str, alt: f64, az: f64) -> Option<(String, HorizontalCoords)> {
        Some((name.to_string(), HorizontalCoords { alt, az }))
    }

    fn assert_centred(view: UnitQuaternion<f64>, alt: f64, az: f64) {
        let seen = view * horizontal_to_cartesian(HorizontalCoords { alt, az });
        assert!((seen - Vector3::z()).norm() < 1e-6, "alt={alt} az={az}: {seen:?}");
        let right = view.inverse() * Vector3::x();
        assert!(right.y.abs() < 1e-6, "horizon is not level at alt={alt} az={az}");
    }

    #[test]
    fn a_pick_ends_centred_and_level_anywhere_in_the_sky() {
        let calibration = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), 0.4);
        let start = UnitQuaternion::identity();
        let t0 = Instant::now();
        for (alt, az) in [(0.7, 0.0), (0.2, 3.1), (-0.5, 4.5), (1.57, 2.0), (0.0, std::f64::consts::PI)] {
            let mut fly = FlyTo::default();
            let first = fly.step(pick("a", alt, az), start, calibration, false, t0);
            assert!(first.unwrap().angle_to(&start) < 1e-6, "starts where the view was");
            let last = fly.step(pick("a", alt, az), start, calibration, false, t0 + FLIGHT);
            assert_centred(last.unwrap() * calibration, alt, az);
            let after = fly.step(pick("a", alt, az), start, calibration, false, t0 + FLIGHT * 2);
            assert!(after.is_none(), "an arrived flight lets the user pan away");
        }
    }

    #[test]
    fn a_drag_or_the_sensors_keep_the_view() {
        let id = UnitQuaternion::identity();
        let t0 = Instant::now();
        let mut fly = FlyTo::default();
        assert!(fly.step(pick("a", 0.5, 1.0), id, id, true, t0).is_none(), "sensors aim");
        assert!(fly.step(pick("b", 0.5, 1.0), id, id, false, t0).is_some());
        fly.cancel();
        assert!(fly.step(pick("b", 0.5, 1.0), id, id, false, t0).is_none(), "dragged");
        assert!(fly.step(None, id, id, false, t0).is_none());
        assert!(fly.step(pick("b", 0.5, 1.0), id, id, false, t0).is_some(), "picked again");
    }
}
