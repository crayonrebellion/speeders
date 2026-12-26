//! The road: a closed line with a width, and the places on it that change a car.

use crate::{Course, PatchKind, Random, Vec2, wrap_angle};
use std::f32::consts::TAU;

/// One point of the center line. The points have a distance of about one meter.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub position: Vec2,
    pub direction: Vec2,
    /// The change of the direction in one meter. A turn to the right is positive.
    pub curvature: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub kind: PatchKind,
    pub position: Vec2,
    pub angle: f32,
    pub radius: f32,
    /// The distance along the track, and the distance to the right of the center line.
    pub along: f32,
    pub side: f32,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub samples: Vec<Sample>,
    /// The distance between two samples.
    pub step: f32,
    pub length: f32,
    pub half_width: f32,
    pub patches: Vec<Patch>,
}

impl Track {
    pub fn new(course: &Course) -> Self {
        let mut random = Random::new(course.seed);
        // Most shapes are good. The generator tries again when two parts of the road are too close.
        let mut best: Option<(f32, Vec<Vec2>)> = None;
        for _ in 0..600 {
            let Some(points) = shape(course, &mut random) else { continue };
            let room = clearance(&points);
            if best.as_ref().is_none_or(|b| room > b.0) {
                best = Some((room, points));
            }
            if room > course.half_width * 2.0 + 15.0 {
                break;
            }
        }
        let (_, points) = best.expect("The generator finds a shape for each course.");
        let mut track = Self::from_points(start_on_straight(points), course.half_width);
        track.add_patches(course, &mut random);
        track
    }

    fn from_points(points: Vec<Vec2>, half_width: f32) -> Self {
        let n = points.len();
        let at = |i: usize| points[i % n];
        let step = points[0].distance(points[1]);
        let directions: Vec<Vec2> = (0..n).map(|i| (at(i + 1) - at(i + n - 1)).normalize()).collect();
        let samples = (0..n)
            .map(|i| {
                let turn = directions[(i + n - 2) % n].angle_to(directions[(i + 2) % n]);
                Sample { position: points[i], direction: directions[i], curvature: turn / (4.0 * step) }
            })
            .collect();
        Self { samples, step, length: n as f32 * step, half_width, patches: vec![] }
    }

    fn add_patches(&mut self, course: &Course, random: &mut Random) {
        let total = course.boosts + course.hazards;
        let first = 45.0;
        let gap = (self.length - first - 45.0) / total.max(1) as f32;
        let mut kinds: Vec<PatchKind> = (0..total).map(|i| if i < course.boosts { PatchKind::Boost } else { course.hazard }).collect();
        random.shuffle(&mut kinds);
        for (i, kind) in kinds.into_iter().enumerate() {
            let mut along = first + gap * (i as f32 + random.between(0.2..=0.8));
            if kind == PatchKind::Boost {
                // Boost arrows in a sharp turn push the car off the road, so they go to a straight part.
                let places = (-12..=12).map(|k| along + k as f32 * gap / 26.0);
                along = places.min_by(|a, b| self.bend_after(*a).total_cmp(&self.bend_after(*b))).unwrap_or(along);
            }
            let radius = if kind == PatchKind::Boost { 2.6 } else { random.between(2.4..=3.4) };
            let limit = self.half_width - radius * 0.8;
            let side = random.between(-limit..=limit);
            let sample = self.sample(along);
            let position = sample.position + sample.direction.perp() * side;
            self.patches.push(Patch { kind, position, angle: sample.direction.to_angle(), radius, along, side });
        }
    }

    /// The sum of the curvature in the next 40 meters.
    fn bend_after(&self, along: f32) -> f32 {
        (0..10).map(|i| self.sample(along + i as f32 * 4.0).curvature.abs()).sum()
    }

    pub fn index(&self, along: f32) -> usize {
        ((along / self.step).round() as i64).rem_euclid(self.samples.len() as i64) as usize
    }

    pub fn sample(&self, along: f32) -> &Sample {
        &self.samples[self.index(along)]
    }

    /// The position at a distance along the track and a distance to the right of the center line.
    pub fn place(&self, along: f32, side: f32) -> Vec2 {
        let sample = self.sample(along);
        sample.position + sample.direction.perp() * side
    }

    /// Finds the nearest sample near the last known one. Returns its number, the distance along the track, and the side.
    pub fn locate(&self, position: Vec2, last: usize) -> (usize, f32, f32) {
        let n = self.samples.len();
        let near = (last + n - 14..=last + n + 14).map(|i| i % n);
        let index = near.min_by(|a, b| self.samples[*a].position.distance_squared(position).total_cmp(&self.samples[*b].position.distance_squared(position))).unwrap_or(last);
        let sample = &self.samples[index];
        let offset = position - sample.position;
        (index, index as f32 * self.step + offset.dot(sample.direction), offset.dot(sample.direction.perp()))
    }

    /// The smallest and the largest corner of the center line.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        self.samples.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), s| (low.min(s.position), high.max(s.position)))
    }
}

/// Makes a closed line with points at equal distances. Returns `None` when a turn stays too sharp.
fn shape(course: &Course, random: &mut Random) -> Option<Vec<Vec2>> {
    let n = course.corners;
    let stretch = random.between(1.05..=1.55);
    let first = random.between(0.0..=TAU);
    let mut is_deep = random.below(2) == 0;
    let corners: Vec<Vec2> = (0..n)
        .map(|i| {
            let angle = TAU * (i as f32 + random.between(-0.32..=0.32)) / n as f32;
            // Deep points pull the road to the middle, so the road also turns to the other side.
            is_deep = !is_deep && random.below(10) < 8;
            let reach = 1.0 - course.twist * if is_deep { random.between(0.75..=1.25) } else { random.between(0.0..=0.3) };
            Vec2::from_angle(first).rotate(Vec2::from_angle(angle) * Vec2::new(stretch, 1.0) * reach.max(0.18))
        })
        .collect();
    let mut points = vec![];
    for i in 0..n {
        let [a, b, c, d] = [corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n], corners[(i + 2) % n]];
        for k in 0..32 {
            let t = k as f32 / 32.0;
            points.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    let mut points = resample(&points, course.length);
    let n = points.len();
    let reach = 5;
    for round in 0..500 {
        let step = points[0].distance(points[1]);
        let mut worst = 0.0f32;
        let old = points.clone();
        for i in 0..n {
            let (before, here, after) = (old[(i + n - reach) % n], old[i], old[(i + reach) % n]);
            let bend = (here - before).angle_to(after - here).abs() / (reach as f32 * step) * course.radius;
            worst = worst.max(bend);
            if bend > 0.92 {
                points[i] = here.lerp((before + after) / 2.0, 0.22);
            }
        }
        if worst < 1.0 {
            // The last small corners go away.
            for _ in 0..8 {
                points = smooth(&points);
            }
            points = resample(&points, course.length);
            // Half of the tracks go in the other direction.
            if random.below(2) == 0 {
                points.reverse();
            }
            return Some(points);
        }
        // The larger turns also become smooth from time to time, so no corner stays between two corrected points.
        points = smooth(&points);
        if round % 4 == 0 {
            points = resample(&points, course.length);
        }
    }
    None
}

fn smooth(points: &[Vec2]) -> Vec<Vec2> {
    let n = points.len();
    (0..n).map(|i| (points[(i + n - 1) % n] + points[i] * 2.0 + points[(i + 1) % n]) / 4.0).collect()
}

/// Puts points at equal distances on a closed line, and changes the size of the line to get the length.
fn resample(points: &[Vec2], length: f32) -> Vec<Vec2> {
    let n = points.len();
    let total: f32 = (0..n).map(|i| points[i].distance(points[(i + 1) % n])).sum();
    let count = length.round() as usize;
    let step = total / count as f32;
    let mut result = Vec::with_capacity(count);
    let (mut i, mut passed) = (0, 0.0);
    for k in 0..count {
        let wanted = k as f32 * step;
        loop {
            let part = points[i % n].distance(points[(i + 1) % n]);
            if passed + part >= wanted || i >= n * 2 {
                result.push(points[i % n].lerp(points[(i + 1) % n], ((wanted - passed) / part.max(1e-6)).clamp(0.0, 1.0)));
                break;
            }
            passed += part;
            i += 1;
        }
    }
    let center = result.iter().sum::<Vec2>() / count as f32;
    result.iter().map(|p| (p - center) * length / total).collect()
}

/// The smallest distance between two parts of the road that do not follow each other.
fn clearance(points: &[Vec2]) -> f32 {
    let n = points.len();
    let mut smallest = f32::MAX;
    for i in (0..n).step_by(3) {
        for j in (i + 60..n).step_by(3) {
            if n - (j - i) >= 60 {
                smallest = smallest.min(points[i].distance_squared(points[j]));
            }
        }
    }
    smallest.sqrt()
}

/// Moves the first point to the middle of the longest straight part. The race starts there.
fn start_on_straight(mut points: Vec<Vec2>) -> Vec<Vec2> {
    let n = points.len();
    let turn = |i: usize| {
        let (a, b, c) = (points[(i + n - 4) % n], points[i % n], points[(i + 4) % n]);
        wrap_angle((b - a).to_angle() - (c - b).to_angle()).abs()
    };
    let bends: Vec<f32> = (0..n).map(turn).collect();
    let cost = |start: usize| (n + start - 36..n + start + 46).map(|i| bends[i % n]).sum::<f32>();
    let start = (0..n).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(0);
    points.rotate_left(start);
    points
}

#[cfg(test)]
mod tests {
    use crate::{RaceId, Track};

    #[test]
    fn all_tracks_have_safe_shapes() {
        for id in RaceId::all() {
            let course = id.course();
            let track = Track::new(&course);
            assert!((track.length - course.length).abs() < 8.0, "{id:?} has the length {}", track.length);
            let sharpest = track.samples.iter().map(|s| s.curvature.abs()).fold(0.0, f32::max);
            assert!(sharpest * course.radius < 1.35, "{id:?} has a turn with the radius {}", 1.0 / sharpest);
            let points: Vec<_> = track.samples.iter().map(|s| s.position).collect();
            assert!(super::clearance(&points) > course.half_width * 2.0 + 9.0, "Two parts of {id:?} are too close: {}", super::clearance(&points));
            assert_eq!(track.patches.len(), course.boosts + course.hazards);
        }
    }

    #[test]
    fn a_place_on_the_track_is_found_again() {
        let track = Track::new(&RaceId::new(3, 2).course());
        let (_, along, side) = track.locate(track.place(200.0, 3.0), track.index(195.0));
        assert!((along - 200.0).abs() < 1.0 && (side - 3.0).abs() < 0.2);
    }
}
