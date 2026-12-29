//! The cameras. Each person has a camera behind the car.

use crate::effects::place;
use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Vec3, vec3};
use speeders_rules::{Car, Race, heading};

const WIDE: f32 = 0.62;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    /// The angle of the view from the bottom to the top. A narrow view gets a larger angle.
    pub angle: f32,
    /// The smallest half width of the picture at the distance 1.
    pub wide: f32,
}

impl Camera {
    /// The half width and the half height of the picture at the distance 1.
    pub fn reach(&self, aspect: f32) -> (f32, f32) {
        // A narrow part of the screen must also show enough of the road to the left and to the right.
        let high = (self.angle / 2.0).tan().max(self.wide / aspect);
        (high * aspect, high)
    }

    pub fn matrix(&self, aspect: f32) -> Mat4 {
        let (_, high) = self.reach(aspect);
        directx::perspective(high.atan() * 2.0, aspect, 0.25, 1600.0) * view::look_at_mat4(self.eye, self.target, Vec3::Y)
    }

    /// The place of a point in the picture, from 0 to 1, and its distance. Returns `None` behind the camera.
    pub fn project(&self, aspect: f32, point: Vec3) -> Option<(f32, f32, f32)> {
        let clip = self.matrix(aspect) * point.extend(1.0);
        (clip.w > 0.5).then(|| (clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5, clip.w))
    }
}

/// Follows a car.
#[derive(Clone, Copy, Debug)]
pub struct Chase {
    angle: f32,
    height: f32,
    distance: f32,
    pub camera: Camera,
}

impl Chase {
    pub fn new(car: &Car) -> Self {
        let mut chase = Self { angle: car.angle, height: car.height, distance: 7.2, camera: Camera { eye: Vec3::ZERO, target: Vec3::X, angle: 0.95, wide: WIDE } };
        chase.advance(0.0, car, 0.0);
        chase
    }

    pub fn advance(&mut self, dt: f32, car: &Car, ground: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        self.angle += speeders_rules::wrap_angle(car.angle - self.angle) * ease(6.5);
        self.height += (car.height - self.height) * ease(9.0);
        let is_fast = car.turbo > 0.0 || car.boost > 0.0;
        self.distance += (if is_fast { 8.3 } else { 7.2 } - self.distance) * ease(4.0);
        self.camera.angle += (if is_fast { 1.12 } else { 0.95 } - self.camera.angle) * ease(4.0);
        let way = heading(self.angle);
        let way = vec3(way.x, 0.0, way.y);
        let base = vec3(car.position.x, self.height, car.position.y);
        self.camera.eye = base - way * self.distance + Vec3::Y * 3.5;
        // The camera does not go under the ground behind the car.
        self.camera.eye.y = self.camera.eye.y.max(ground + 1.0);
        self.camera.target = base + way * 5.5 + Vec3::Y * 1.0;
    }
}

/// Flies along the road behind the menus.
pub fn flight(race: &Race, time: f32) -> Camera {
    let track = &race.track;
    let along = time * 13.0;
    let at = |along: f32, side: f32, up: f32| {
        // `place` gives the nearest sample. The camera needs the way between two samples, because a jump of one meter is visible.
        let part = along / track.step;
        let sample = |i: f32| track.place(i * track.step, side);
        let p = sample(part.floor()).lerp(sample(part.floor() + 1.0), part.fract());
        vec3(p.x, race.land.height(p, side.abs() - track.half_width) + up, p.y)
    };
    // The mean of some points gives a smooth way.
    let mean = |from: f32, side: f32, up: f32| (0..9).map(|i| at(from + i as f32 * 5.0, side, up)).sum::<Vec3>() / 9.0;
    let side = (time * 0.17).sin() * 7.0;
    Camera { eye: mean(along, side, 8.0 + 2.5 * (time * 0.23).sin()), target: mean(along + 34.0, 0.0, 1.5), angle: 0.95, wide: WIDE }
}

/// Turns around the first car after a race.
pub fn orbit(car: &Car, time: f32) -> Camera {
    let center = place(car) + Vec3::Y * 0.8;
    let angle = car.angle + 0.5 + time * 0.3;
    let out = vec3(angle.cos(), 0.0, angle.sin());
    // The car is in the left half of the picture, because the results are in the right half.
    let side = Vec3::Y.cross(out) * 2.5;
    Camera { eye: center + out * 8.6 + Vec3::Y * 2.3, target: center + side, angle: 0.8, wide: WIDE }
}
