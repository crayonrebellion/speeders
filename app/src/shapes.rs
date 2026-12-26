//! The simple shapes that make the cars, the scenery, and the effects. The game calculates all of them.

use crate::garage::Topper;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use speeders_rules::{CarKind, PropKind};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub type Rgb = [f32; 3];

pub const fn hex(color: u32) -> Rgb {
    [((color >> 16) & 255) as f32 / 255.0, ((color >> 8) & 255) as f32 / 255.0, (color & 255) as f32 / 255.0]
}

/// The numbers of the materials in `world.wgsl`.
pub mod material {
    pub const PLAIN: f32 = 0.0;
    pub const PAINT: f32 = 1.0;
    pub const GLASS: f32 = 2.0;
    pub const METAL: f32 = 3.0;
    pub const GLOW: f32 = 4.0;
    pub const ROAD: f32 = 5.0;
    pub const GROUND: f32 = 6.0;
    pub const WATER: f32 = 7.0;
    pub const WINDOWS: f32 = 8.0;
    pub const LEAF: f32 = 9.0;
    pub const BANNER: f32 = 10.0;
    pub const PUFF: f32 = 20.0;
    pub const SHADOW: f32 = 21.0;
    pub const OIL: f32 = 22.0;
    pub const ICE: f32 = 23.0;
    pub const BUBBLE: f32 = 24.0;
    pub const BOOST: f32 = 25.0;
    pub const MUD: f32 = 26.0;
    pub const SPARK: f32 = 27.0;
}
use material::*;

/// The layout must match `Vertex` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub color: Rgb,
    pub material: f32,
    pub uv: Vec2,
}

/// A list of triangles. Each triangle has its own flat normal.
#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    color: Rgb,
    material: f32,
}

impl Mesh {
    pub fn ink(&mut self, color: u32, material: f32) -> &mut Self {
        (self.color, self.material) = (hex(color), material);
        self
    }

    pub fn tint(&mut self, color: Rgb, material: f32) -> &mut Self {
        (self.color, self.material) = (color, material);
        self
    }

    pub fn triangle(&mut self, points: [Vec3; 3], uv: [Vec2; 3]) {
        let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or(Vec3::Y);
        for (position, uv) in points.into_iter().zip(uv) {
            self.vertices.push(Vertex { position, normal, color: self.color, material: self.material, uv });
        }
    }

    /// The corners go around the shape against the clock, as seen from the outside.
    pub fn quad(&mut self, [a, b, c, d]: [Vec3; 4]) {
        let uv = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)];
        self.triangle([a, b, c], [uv[0], uv[1], uv[2]]);
        self.triangle([a, c, d], [uv[0], uv[2], uv[3]]);
    }

    /// Connects rings of points. Each ring has the same number of points.
    fn loft(&mut self, rings: &[Vec<Vec3>]) -> &mut Self {
        for pair in rings.windows(2) {
            let n = pair[0].len();
            for i in 0..n {
                let k = (i + 1) % n;
                self.quad([pair[0][i], pair[0][k], pair[1][k], pair[1][i]]);
            }
        }
        for (ring, is_first) in [(&rings[0], true), (&rings[rings.len() - 1], false)] {
            for i in 1..ring.len() - 1 {
                let (a, b, c) = (ring[0], ring[i], ring[i + 1]);
                self.triangle(if is_first { [a, c, b] } else { [a, b, c] }, [Vec2::ZERO; 3]);
            }
        }
        self
    }

    pub fn block(&mut self, center: Vec3, size: Vec3) -> &mut Self {
        self.taper(center - Vec3::Y * size.y / 2.0, size, 1.0)
    }

    /// A block on a base point. The top is smaller than the bottom by a factor.
    pub fn taper(&mut self, base: Vec3, size: Vec3, top: f32) -> &mut Self {
        let ring = |y: f32, s: f32| {
            let (x, z) = (size.x / 2.0 * s, size.z / 2.0 * s);
            vec![base + vec3(-x, y, z), base + vec3(x, y, z), base + vec3(x, y, -z), base + vec3(-x, y, -z)]
        };
        self.loft(&[ring(0.0, 1.0), ring(size.y, top)])
    }

    /// Rings around a line that starts at a point. Each ring has a distance along the line and a radius.
    fn turned(&mut self, base: Vec3, axis: Vec3, sides: usize, profile: &[(f32, f32)]) -> &mut Self {
        let turn = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
        let rings: Vec<Vec<Vec3>> = profile
            .iter()
            .map(|(along, radius)| (0..sides).map(|i| -TAU * i as f32 / sides as f32).map(|a| base + turn * vec3(a.cos() * radius, *along, a.sin() * radius)).collect())
            .collect();
        self.loft(&rings)
    }

    fn cylinder(&mut self, base: Vec3, axis: Vec3, radius: f32, sides: usize) -> &mut Self {
        self.turned(base, axis, sides, &[(0.0, radius), (axis.length(), radius)])
    }

    fn cone(&mut self, base: Vec3, height: f32, radius: f32, sides: usize) -> &mut Self {
        self.turned(base, Vec3::Y, sides, &[(0.0, radius), (height, 0.01)])
    }

    fn ball(&mut self, center: Vec3, size: Vec3, sides: usize) -> &mut Self {
        let start = self.vertices.len();
        let rows = sides / 2 + 1;
        let profile: Vec<(f32, f32)> = (0..=rows).map(|i| PI * i as f32 / rows as f32).map(|a| (-a.cos(), a.sin().max(0.01))).collect();
        self.turned(Vec3::ZERO, Vec3::Y, sides, &profile);
        for v in &mut self.vertices[start..] {
            v.normal = (v.normal / size).normalize_or(Vec3::Y);
            v.position = v.position * size + center;
        }
        self
    }

    /// Moves random corners a little, so a round shape looks like a rock or a crown of leaves.
    fn rough(&mut self, from: usize, amount: f32) -> &mut Self {
        for triangle in self.vertices[from..].chunks_mut(3) {
            for v in triangle.iter_mut() {
                let p = v.position * 7.3;
                let shift = vec3((p.x * 1.7 + p.y * 2.9).sin(), (p.y * 2.3 + p.z * 1.9).sin(), (p.z * 2.1 + p.x * 3.1).sin());
                v.position += shift * amount;
            }
            let normal = (triangle[1].position - triangle[0].position).cross(triangle[2].position - triangle[0].position).normalize_or(Vec3::Y);
            triangle.iter_mut().for_each(|v| v.normal = normal);
        }
        self
    }

    /// Turns the last part of the mesh around a point.
    fn turn(&mut self, from: usize, around: Vec3, turn: Quat) -> &mut Self {
        for v in &mut self.vertices[from..] {
            v.position = around + turn * (v.position - around);
            v.normal = turn * v.normal;
        }
        self
    }

    /// A body from sections along the car. The sides are flat, and the top is narrower than the shoulder.
    fn hull(&mut self, sections: &[Section]) -> &mut Self {
        let rings: Vec<Vec<Vec3>> = sections
            .iter()
            .map(|s| {
                let (low, wide, top) = (s.wide * 0.93, s.wide, s.top);
                [(-low, s.low), (-wide, s.shoulder), (-top, s.high), (top, s.high), (wide, s.shoulder), (low, s.low)].iter().map(|(z, y)| vec3(s.x, *y, *z)).collect()
            })
            .collect();
        self.loft(&rings)
    }

    /// Makes the mesh again on the other side of the car.
    fn mirror(&mut self, from: usize) -> &mut Self {
        let copy: Vec<Vertex> = self.vertices[from..].to_vec();
        for triangle in copy.chunks(3) {
            for i in [0, 2, 1] {
                let mut v = triangle[i];
                (v.position.z, v.normal.z) = (-v.position.z, -v.normal.z);
                self.vertices.push(v);
            }
        }
        self
    }
}

/// One section of a car body at the position `x`. The front of the car has the larger `x`.
struct Section {
    x: f32,
    low: f32,
    shoulder: f32,
    high: f32,
    wide: f32,
    top: f32,
}

const fn section(x: f32, low: f32, shoulder: f32, high: f32, wide: f32, top: f32) -> Section {
    Section { x, low, shoulder, high, wide, top }
}

/// The places of the wheels: the distance to the front axle, to the rear axle, and to the side, and the two radii.
pub struct Wheels {
    pub front: f32,
    pub rear: f32,
    pub side: f32,
    pub front_radius: f32,
    pub rear_radius: f32,
}

pub fn wheels(kind: CarKind) -> Wheels {
    let (front, rear, side, front_radius, rear_radius) = match kind {
        CarKind::Classic => (1.08, -1.05, 0.82, 0.38, 0.38),
        CarKind::Sport => (1.22, -1.18, 0.92, 0.38, 0.41),
        CarKind::Formula => (1.35, -1.25, 0.95, 0.4, 0.47),
        CarKind::Buggy => (1.2, -1.15, 1.0, 0.48, 0.54),
        CarKind::Pickup => (1.25, -1.2, 0.93, 0.5, 0.5),
        CarKind::HotRod => (1.45, -1.1, 0.88, 0.36, 0.56),
    };
    Wheels { front, rear, side, front_radius, rear_radius }
}

const TRIM: u32 = 0x24262B;
const LAMP: u32 = 0xFFF6D8;
const REAR: u32 = 0xFF3B30;

fn lamps(m: &mut Mesh, front: Vec3, rear: Vec3, size: f32) {
    let from = m.vertices.len();
    m.ink(LAMP, GLOW).turned(front - Vec3::X * 0.06, Vec3::X, 10, &[(0.0, size), (0.1, size * 0.9)]);
    m.ink(REAR, GLOW).block(rear, vec3(0.08, size * 0.9, size * 1.7));
    m.mirror(from);
}

/// A driver with a helmet for the open cars.
fn driver(m: &mut Mesh, seat: Vec3) {
    m.ink(0x3A4A66, PLAIN).taper(seat - Vec3::Y * 0.1, vec3(0.34, 0.42, 0.5), 0.8);
    m.ink(0xFFFFFF, PAINT).ball(seat + Vec3::Y * 0.5, Vec3::splat(0.27), 10);
    m.ink(0x1B2A3A, GLASS).block(seat + vec3(0.17, 0.5, 0.0), vec3(0.22, 0.14, 0.36));
}

/// The body of a car. The wheels are separate, because they turn.
pub fn car(kind: CarKind) -> Mesh {
    let mut m = Mesh::default();
    match kind {
        CarKind::Classic => {
            m.ink(0xFFFFFF, PAINT).hull(&[
                section(-1.78, 0.42, 0.62, 0.72, 0.62, 0.42),
                section(-1.5, 0.3, 0.66, 1.0, 0.86, 0.6),
                section(-0.8, 0.26, 0.7, 1.08, 0.9, 0.68),
                section(0.75, 0.26, 0.7, 1.02, 0.9, 0.66),
                section(1.5, 0.3, 0.64, 0.88, 0.84, 0.5),
                section(1.8, 0.42, 0.56, 0.66, 0.6, 0.36),
            ]);
            m.ink(0x20303C, GLASS).hull(&[section(-1.28, 0.95, 1.0, 1.05, 0.66, 0.6), section(-0.78, 0.95, 1.05, 1.5, 0.74, 0.54), section(0.2, 0.95, 1.05, 1.52, 0.74, 0.54), section(0.82, 0.9, 0.95, 1.0, 0.68, 0.6)]);
            m.ink(0xFFFFFF, PAINT).hull(&[section(-0.86, 1.46, 1.5, 1.56, 0.6, 0.48), section(-0.3, 1.48, 1.54, 1.64, 0.62, 0.46), section(0.3, 1.46, 1.51, 1.57, 0.6, 0.46)]);
            let from = m.vertices.len();
            for (x, width) in [(1.08, 0.62), (-1.05, 0.66)] {
                m.ink(0xFFFFFF, PAINT).ball(vec3(x, 0.52, 0.76), vec3(width, 0.36, 0.26), 12);
            }
            m.mirror(from);
            m.ink(0xD5D9DE, METAL).block(vec3(1.82, 0.4, 0.0), vec3(0.12, 0.12, 1.4)).block(vec3(-1.82, 0.42, 0.0), vec3(0.12, 0.12, 1.4));
            lamps(&mut m, vec3(1.62, 0.7, 0.5), vec3(-1.78, 0.575, 0.4), 0.16);
        }
        CarKind::Sport => {
            m.ink(0xFFFFFF, PAINT).hull(&[
                section(-1.95, 0.4, 0.66, 0.78, 0.78, 0.66),
                section(-1.5, 0.24, 0.66, 0.92, 0.98, 0.72),
                section(-0.5, 0.2, 0.58, 0.86, 0.96, 0.7),
                section(0.7, 0.2, 0.55, 0.78, 0.96, 0.72),
                section(1.6, 0.22, 0.46, 0.6, 0.94, 0.7),
                section(2.12, 0.28, 0.34, 0.42, 0.72, 0.55),
            ]);
            m.ink(0x18242E, GLASS).hull(&[section(-1.45, 0.82, 0.86, 0.92, 0.66, 0.55), section(-0.55, 0.78, 0.88, 1.24, 0.72, 0.5), section(0.05, 0.75, 0.84, 1.23, 0.72, 0.5), section(0.98, 0.66, 0.7, 0.74, 0.68, 0.6)]);
            m.ink(0xFFFFFF, PAINT).hull(&[section(-0.8, 1.17, 1.2, 1.24, 0.53, 0.42), section(-0.3, 1.21, 1.25, 1.3, 0.54, 0.42), section(0.1, 1.2, 1.22, 1.26, 0.53, 0.42)]);
            m.ink(TRIM, PLAIN).block(vec3(2.0, 0.27, 0.0), vec3(0.3, 0.06, 1.5)).block(vec3(-1.86, 0.34, 0.0), vec3(0.25, 0.18, 1.3));
            let from = m.vertices.len();
            m.ink(TRIM, PLAIN).block(vec3(-0.75, 0.62, 0.95), vec3(0.5, 0.2, 0.06));
            m.ink(LAMP, GLOW).block(vec3(1.83, 0.47, 0.58), vec3(0.22, 0.07, 0.34));
            m.ink(REAR, GLOW).block(vec3(-1.95, 0.66, 0.44), vec3(0.06, 0.08, 0.56));
            m.mirror(from);
        }
        CarKind::Formula => {
            m.ink(0xFFFFFF, PAINT).hull(&[
                section(-1.7, 0.34, 0.5, 0.72, 0.24, 0.16),
                section(-0.9, 0.22, 0.52, 0.98, 0.44, 0.18),
                section(-0.35, 0.2, 0.5, 0.74, 0.5, 0.36),
                section(0.45, 0.2, 0.48, 0.66, 0.42, 0.32),
                section(1.4, 0.26, 0.4, 0.5, 0.24, 0.17),
                section(2.2, 0.26, 0.32, 0.38, 0.13, 0.1),
            ]);
            let from = m.vertices.len();
            m.hull(&[section(-1.0, 0.2, 0.36, 0.44, 0.02, 0.02), section(0.35, 0.2, 0.4, 0.5, 0.02, 0.02)]);
            m.vertices.truncate(from);
            m.ink(0xFFFFFF, PAINT).taper(vec3(-0.35, 0.18, 0.6), vec3(1.5, 0.34, 0.5), 0.78);
            m.ink(TRIM, PLAIN).block(vec3(-1.62, 0.78, 0.62), vec3(0.62, 0.62, 0.05));
            m.ink(TRIM, METAL).cylinder(vec3(1.35, 0.4, 0.15), vec3(0.0, 0.0, 0.7), 0.035, 6).cylinder(vec3(-1.25, 0.45, 0.2), vec3(0.0, 0.0, 0.65), 0.04, 6);
            m.mirror(from);
            m.ink(0xFFFFFF, PAINT).block(vec3(-1.66, 1.04, 0.0), vec3(0.5, 0.07, 1.26)).block(vec3(2.02, 0.22, 0.0), vec3(0.42, 0.06, 1.7));
            m.ink(REAR, GLOW).block(vec3(-1.74, 0.52, 0.0), vec3(0.06, 0.16, 0.22));
            driver(&mut m, vec3(0.0, 0.52, 0.0));
        }
        CarKind::Buggy => {
            m.ink(0xFFFFFF, PAINT).hull(&[
                section(-1.5, 0.52, 0.76, 0.92, 0.52, 0.4),
                section(-0.8, 0.36, 0.72, 0.96, 0.66, 0.54),
                section(0.3, 0.34, 0.66, 0.84, 0.66, 0.54),
                section(1.1, 0.42, 0.68, 0.82, 0.56, 0.42),
                section(1.7, 0.52, 0.6, 0.68, 0.36, 0.26),
            ]);
            let from = m.vertices.len();
            for (a, b) in [
                (vec3(0.62, 0.8, 0.6), vec3(0.1, 1.72, 0.5)),
                (vec3(0.1, 1.72, 0.5), vec3(-0.8, 1.72, 0.5)),
                (vec3(-0.8, 1.72, 0.5), vec3(-1.4, 0.86, 0.46)),
                (vec3(-0.8, 1.72, 0.5), vec3(-0.75, 0.9, 0.6)),
            ] {
                m.ink(0xC9CED6, METAL).cylinder(a, b - a, 0.05, 6);
            }
            m.ink(TRIM, METAL).cylinder(vec3(1.2, 0.5, 0.3), vec3(0.0, 0.0, 0.66), 0.05, 6).cylinder(vec3(-1.15, 0.56, 0.3), vec3(0.0, 0.0, 0.66), 0.05, 6);
            m.mirror(from);
            m.ink(0xC9CED6, METAL).cylinder(vec3(0.1, 1.72, -0.5), Vec3::Z, 0.05, 6).cylinder(vec3(-0.8, 1.72, -0.5), Vec3::Z, 0.05, 6).cylinder(vec3(1.78, 0.62, -0.55), Vec3::Z * 1.1, 0.06, 6);
            m.ink(TRIM, METAL).block(vec3(-1.35, 0.98, 0.0), vec3(0.6, 0.4, 0.6));
            lamps(&mut m, vec3(1.56, 0.86, 0.26), vec3(-1.52, 0.78, 0.34), 0.15);
            driver(&mut m, vec3(-0.25, 0.86, 0.0));
        }
        CarKind::Pickup => {
            m.ink(0xFFFFFF, PAINT).hull(&[
                section(-1.95, 0.46, 0.8, 1.06, 0.9, 0.86),
                section(-0.35, 0.42, 0.8, 1.06, 0.94, 0.88),
                section(0.9, 0.42, 0.8, 1.06, 0.94, 0.84),
                section(1.75, 0.46, 0.78, 0.98, 0.9, 0.76),
                section(1.98, 0.5, 0.72, 0.84, 0.82, 0.66),
            ]);
            m.ink(TRIM, PLAIN).block(vec3(-1.18, 1.07, 0.0), vec3(1.36, 0.04, 1.44));
            let from = m.vertices.len();
            m.ink(0xFFFFFF, PAINT).block(vec3(-1.16, 1.14, 0.8), vec3(1.6, 0.18, 0.13));
            m.mirror(from);
            m.ink(0xFFFFFF, PAINT).block(vec3(-1.9, 1.14, 0.0), vec3(0.12, 0.18, 1.7));
            m.ink(0x20303C, GLASS).hull(&[section(-0.42, 1.0, 1.06, 1.62, 0.82, 0.68), section(0.35, 1.0, 1.06, 1.62, 0.82, 0.68), section(0.92, 1.0, 1.03, 1.06, 0.8, 0.72)]);
            m.ink(0xFFFFFF, PAINT).hull(&[section(-0.48, 1.58, 1.62, 1.7, 0.74, 0.64), section(0.4, 1.58, 1.62, 1.7, 0.74, 0.64)]);
            m.ink(0xD5D9DE, METAL).block(vec3(2.02, 0.52, 0.0), vec3(0.16, 0.18, 1.76)).block(vec3(-2.0, 0.52, 0.0), vec3(0.14, 0.16, 1.7));
            m.ink(TRIM, PLAIN).block(vec3(1.96, 0.76, 0.0), vec3(0.1, 0.16, 0.86));
            m.ink(LAMP, GLOW).block(vec3(0.3, 1.78, 0.0), vec3(0.14, 0.14, 1.0));
            lamps(&mut m, vec3(1.94, 0.76, 0.62), vec3(-1.95, 0.84, 0.76), 0.14);
        }
        CarKind::HotRod => {
            m.ink(0xFFFFFF, PAINT).hull(&[
                section(-1.6, 0.42, 0.7, 0.98, 0.56, 0.4),
                section(-1.1, 0.32, 0.72, 1.12, 0.74, 0.62),
                section(0.1, 0.3, 0.7, 1.04, 0.72, 0.6),
                section(0.2, 0.32, 0.6, 0.76, 0.5, 0.4),
                section(1.75, 0.36, 0.6, 0.76, 0.38, 0.3),
            ]);
            m.ink(0x20303C, GLASS).hull(&[section(-1.1, 1.06, 1.1, 1.34, 0.6, 0.5), section(-0.1, 1.0, 1.06, 1.36, 0.6, 0.5), section(0.14, 1.0, 1.02, 1.06, 0.6, 0.55)]);
            m.ink(0xFFFFFF, PAINT).hull(&[section(-1.22, 1.3, 1.34, 1.4, 0.56, 0.46), section(-0.04, 1.32, 1.36, 1.43, 0.56, 0.46)]);
            m.ink(0xD5D9DE, METAL).block(vec3(1.8, 0.6, 0.0), vec3(0.08, 0.62, 0.62)).block(vec3(0.85, 0.86, 0.0), vec3(0.7, 0.26, 0.4));
            m.cylinder(vec3(0.7, 0.96, 0.0), Vec3::Y * 0.24, 0.16, 8).cylinder(vec3(1.02, 0.96, 0.0), Vec3::Y * 0.24, 0.16, 8);
            let from = m.vertices.len();
            for i in 0..4 {
                let x = 0.42 + i as f32 * 0.26;
                m.ink(0xD5D9DE, METAL).cylinder(vec3(x, 0.72, 0.36), vec3(-0.12, -0.1, 0.24), 0.05, 6);
            }
            m.cylinder(vec3(1.2, 0.52, 0.56), vec3(-1.7, -0.1, 0.1), 0.07, 8);
            m.ink(TRIM, METAL).cylinder(vec3(1.45, 0.42, 0.2), vec3(0.0, 0.0, 0.6), 0.05, 6);
            m.mirror(from);
            lamps(&mut m, vec3(1.62, 0.86, 0.46), vec3(-1.6, 0.72, 0.36), 0.15);
        }
    }
    m
}

/// A wheel with the radius 1. The axle goes to the side of the car.
pub fn wheel() -> Mesh {
    let mut m = Mesh::default();
    m.ink(0x1D1E22, PLAIN).turned(vec3(0.0, 0.0, -0.36), Vec3::Z, 18, &[(0.0, 0.86), (0.1, 1.0), (0.62, 1.0), (0.72, 0.86)]);
    let from = m.vertices.len();
    m.ink(0xDDE1E6, METAL).turned(vec3(0.0, 0.0, 0.3), Vec3::Z, 14, &[(0.0, 0.62), (0.1, 0.56)]);
    m.ink(0x5A5F68, METAL);
    for i in 0..5 {
        let angle = TAU * i as f32 / 5.0;
        m.turned(vec3(angle.cos() * 0.34, angle.sin() * 0.34, 0.38), Vec3::Z, 6, &[(0.0, 0.12), (0.05, 0.1)]);
    }
    m.mirror(from);
    m
}

/// The place on the roof for the thing that a player selects.
pub fn roof(kind: CarKind) -> Vec3 {
    match kind {
        CarKind::Classic => vec3(-0.3, 1.63, 0.0),
        CarKind::Sport => vec3(-0.3, 1.29, 0.0),
        CarKind::Formula => vec3(-0.02, 1.27, 0.0),
        CarKind::Buggy => vec3(-0.3, 1.74, 0.0),
        CarKind::Pickup => vec3(-0.15, 1.7, 0.0),
        CarKind::HotRod => vec3(-0.65, 1.42, 0.0),
    }
}

pub fn topper(topper: Topper) -> Mesh {
    let mut m = Mesh::default();
    match topper {
        Topper::Nothing => {}
        Topper::Flag => {
            m.ink(0xE8EAED, METAL).cylinder(vec3(-0.4, 0.0, 0.0), Vec3::Y * 1.3, 0.03, 6);
            m.ink(0xFFFFFF, BANNER);
            for i in 0..4 {
                let x = |i: usize| -0.42 - 0.19 * i as f32;
                let z = |i: usize| (i as f32 * 1.5).sin() * 0.07;
                let (a, b) = (vec3(x(i), 0.78, z(i)), vec3(x(i + 1), 0.78, z(i + 1)));
                let up = Vec3::Y * 0.5;
                let from = m.vertices.len();
                m.quad([a, b, b + up, a + up]);
                m.quad([b, a, a + up, b + up]);
                m.vertices[from..].iter_mut().for_each(|v| v.uv = vec2(-v.position.x * 5.0, v.position.y * 5.0));
            }
        }
        Topper::Crown => {
            m.ink(0xFFC83D, METAL).turned(Vec3::ZERO, Vec3::Y, 10, &[(0.0, 0.3), (0.22, 0.34)]);
            for i in 0..5 {
                let angle = TAU * i as f32 / 5.0;
                let p = vec3(angle.cos() * 0.29, 0.2, angle.sin() * 0.29);
                m.ink(0xFFC83D, METAL).cone(p, 0.28, 0.12, 6);
                m.ink([0xE5484D, 0x3E8BFF, 0x36B37E, 0xB26BFF, 0xFF8A3D][i], GLOW).ball(p + Vec3::Y * 0.3, Vec3::splat(0.055), 6);
            }
        }
        Topper::Horns => {
            let from = m.vertices.len();
            m.ink(0xF4EBD9, PLAIN).cylinder(vec3(0.0, 0.05, 0.1), vec3(0.0, 0.06, 0.42), 0.12, 8);
            m.turned(vec3(0.0, 0.1, 0.5), vec3(0.0, 0.7, 0.35), 8, &[(0.0, 0.12), (0.3, 0.09), (0.62, 0.01)]);
            m.mirror(from);
        }
        Topper::Duck => {
            m.ink(0xFFD21F, PLAIN).ball(vec3(-0.04, 0.24, 0.0), vec3(0.4, 0.26, 0.28), 10).ball(vec3(0.24, 0.6, 0.0), Vec3::splat(0.22), 10);
            m.cone(vec3(-0.4, 0.26, 0.0), 0.24, 0.12, 6);
            m.ink(0xFF8A1F, PLAIN).block(vec3(0.48, 0.57, 0.0), vec3(0.2, 0.06, 0.18));
            let from = m.vertices.len();
            m.ink(0x14161A, PLAIN).ball(vec3(0.38, 0.67, 0.13), Vec3::splat(0.045), 6);
            m.mirror(from);
        }
        Topper::Propeller => {
            m.ink(0xE5484D, PLAIN).turned(Vec3::ZERO, Vec3::Y, 10, &[(0.0, 0.34), (0.12, 0.31), (0.24, 0.18), (0.28, 0.02)]);
            m.ink(0x3E8BFF, PLAIN).cylinder(Vec3::Y * 0.26, Vec3::Y * 0.2, 0.03, 6);
            m.ink(0xFFD21F, PLAIN).block(vec3(0.27, 0.46, 0.0), vec3(0.5, 0.03, 0.12));
            m.ink(0x36B37E, PLAIN).block(vec3(-0.27, 0.46, 0.0), vec3(0.5, 0.03, 0.12));
        }
        Topper::Ears => {
            let from = m.vertices.len();
            m.ink(0xFFFFFF, PAINT).taper(vec3(0.0, 0.0, 0.32), vec3(0.16, 0.42, 0.34), 0.06);
            m.ink(0xFFB3C7, PLAIN).taper(vec3(0.05, 0.02, 0.32), vec3(0.12, 0.3, 0.2), 0.08);
            m.mirror(from);
        }
        Topper::Rocket => {
            m.ink(0xF2F4F7, METAL).turned(vec3(-0.62, 0.26, 0.0), Vec3::X, 10, &[(0.0, 0.12), (0.1, 0.18), (0.85, 0.18), (1.2, 0.02)]);
            m.ink(0xE5484D, PLAIN).turned(vec3(0.22, 0.26, 0.0), Vec3::X, 10, &[(0.0, 0.185), (0.35, 0.03)]);
            for i in 0..3 {
                let from = m.vertices.len();
                m.block(vec3(-0.52, 0.5, 0.0), vec3(0.26, 0.26, 0.04));
                m.turn(from, vec3(-0.52, 0.26, 0.0), Quat::from_rotation_x(TAU * i as f32 / 3.0));
            }
            m.ink(0xFFB020, GLOW).turned(vec3(-0.62, 0.26, 0.0), -Vec3::X, 8, &[(0.0, 0.1), (0.3, 0.01)]);
        }
    }
    m
}

/// A trunk with some crowns of leaves.
fn tree(m: &mut Mesh, trunk: u32, height: f32, crowns: &[(Vec3, f32, u32)]) {
    m.ink(trunk, PLAIN).turned(-Vec3::Y * 0.5, Vec3::Y, 7, &[(0.0, 0.34), (0.8, 0.22), (height + 0.5, 0.16)]);
    for (center, size, color) in crowns {
        let from = m.vertices.len();
        m.ink(*color, LEAF).ball(*center, vec3(*size, size * 0.88, *size), 9).rough(from, 0.11 * size);
    }
}

fn palm(m: &mut Mesh, trunk: u32, leaf: [u32; 2]) {
    let mut base = -Vec3::Y * 0.4;
    for i in 0..6 {
        let next = base + vec3(0.05 + 0.07 * i as f32, 0.85, 0.0);
        m.ink(trunk, PLAIN).turned(base, next - base, 7, &[(0.0, 0.24 - i as f32 * 0.02), ((next - base).length(), 0.19 - i as f32 * 0.02)]);
        base = next;
    }
    for i in 0..8 {
        let turn = Mat3::from_rotation_y(TAU * i as f32 / 8.0 + 0.2);
        m.ink(leaf[i % 2], LEAF);
        let mut before = (Vec3::ZERO, 0.12);
        for k in 1..=4 {
            let t = k as f32 / 4.0;
            let here = (vec3(t * 2.5, 0.65 * t - 1.75 * t * t, 0.0), 0.46 * (1.0 - t).sqrt() + 0.02);
            for side in [-1.0, 1.0] {
                let edge = |(p, w): (Vec3, f32)| p + vec3(0.0, -w * 0.45, w * side);
                let quad = [before.0, here.0, edge(here), edge(before)].map(|p| base + turn * p);
                m.quad(quad);
                m.quad([quad[1], quad[0], quad[3], quad[2]]);
            }
            before = here;
        }
    }
    m.ink(0x6B4423, PLAIN).ball(base + vec3(0.2, -0.2, 0.12), Vec3::splat(0.17), 6).ball(base + vec3(-0.12, -0.22, 0.16), Vec3::splat(0.17), 6);
}

fn rock(m: &mut Mesh, color: u32, center: Vec3, size: Vec3) {
    let from = m.vertices.len();
    m.ink(color, PLAIN).ball(center, size, 8).rough(from, 0.13 * size.min_element());
}

pub fn prop(kind: PropKind) -> Mesh {
    let mut m = Mesh::default();
    match kind {
        PropKind::Tree => tree(&mut m, 0x7A5230, 2.2, &[(vec3(0.0, 3.5, 0.0), 1.6, 0x4FA548), (vec3(0.8, 2.8, 0.5), 1.05, 0x5DB552), (vec3(-0.7, 3.0, -0.5), 1.15, 0x43933F)]),
        PropKind::OrangeTree => tree(&mut m, 0x5E3F28, 2.4, &[(vec3(0.0, 3.8, 0.0), 1.65, 0xE8822B), (vec3(0.8, 3.0, 0.5), 1.1, 0xF2A03A), (vec3(-0.8, 3.1, -0.4), 1.15, 0xD96C1F)]),
        PropKind::RedTree => tree(&mut m, 0x5E3F28, 2.4, &[(vec3(0.0, 3.9, 0.0), 1.5, 0xC4402E), (vec3(0.6, 3.0, -0.6), 1.15, 0xD9573A), (vec3(-0.6, 3.1, 0.6), 1.1, 0xA93226)]),
        PropKind::Bush => {
            for (p, s, c) in [(vec3(0.0, 0.45, 0.0), 0.85, 0x4C9E45), (vec3(0.7, 0.35, 0.3), 0.6, 0x5DB552)] {
                let from = m.vertices.len();
                m.ink(c, LEAF).ball(p, vec3(s, s * 0.8, s), 8).rough(from, 0.08);
            }
        }
        PropKind::Flowers => {
            for i in 0..7 {
                let angle = i as f32 * 2.4;
                let p = vec3(angle.cos(), 0.0, angle.sin()) * (0.2 + 0.12 * i as f32);
                m.ink(0x4C9E45, LEAF).cylinder(p, Vec3::Y * 0.34, 0.025, 4);
                m.ink([0xFFFFFF, 0xFFD94A, 0xFF7FA8, 0xB58CFF][i % 4], LEAF).turned(p + Vec3::Y * 0.32, Vec3::Y, 6, &[(0.0, 0.04), (0.08, 0.15), (0.1, 0.02)]);
            }
        }
        PropKind::Windmill => {
            m.ink(0xF3EEE2, PLAIN).turned(-Vec3::Y * 0.5, Vec3::Y, 8, &[(0.0, 1.7), (6.0, 1.05)]);
            m.ink(0xB5432F, PLAIN).cone(Vec3::Y * 5.5, 1.5, 1.35, 8);
            m.ink(0x6B4A2F, PLAIN).block(vec3(1.6, 0.8, 0.0), vec3(0.12, 1.7, 0.9)).cylinder(vec3(0.9, 5.2, 0.0), Vec3::X * 0.7, 0.14, 6);
            for i in 0..4 {
                let from = m.vertices.len();
                m.ink(0xFFFFFF, PLAIN).block(vec3(1.55, 7.0, 0.3), vec3(0.06, 3.0, 0.7)).ink(0x6B4A2F, PLAIN).block(vec3(1.5, 6.6, 0.0), vec3(0.09, 3.4, 0.1));
                m.turn(from, vec3(1.5, 5.2, 0.0), Quat::from_rotation_x(FRAC_PI_2 * i as f32 + 0.5));
            }
        }
        PropKind::House => {
            m.ink(0xE9D9BE, WINDOWS).block(vec3(0.0, 1.6, 0.0), vec3(5.2, 4.2, 4.4));
            m.ink(0xB5432F, PLAIN).loft(&[
                vec![vec3(-2.9, 3.6, 2.6), vec3(-2.9, 3.6, -2.6), vec3(-2.9, 5.6, 0.0)],
                vec![vec3(2.9, 3.6, 2.6), vec3(2.9, 3.6, -2.6), vec3(2.9, 5.6, 0.0)],
            ]);
            m.ink(0x7C8796, PLAIN).block(vec3(1.3, 5.2, 0.9), vec3(0.6, 1.4, 0.6));
        }
        PropKind::Palm => palm(&mut m, 0x9C7446, [0x3FA34D, 0x57B85C]),
        PropKind::Umbrella => {
            m.ink(0xF2F2F2, PLAIN).cylinder(-Vec3::Y * 0.4, Vec3::Y * 2.8, 0.05, 6);
            for i in 0..8 {
                let at = |i: usize, y: f32, r: f32| vec3((TAU * i as f32 / 8.0).cos() * r, y, -(TAU * i as f32 / 8.0).sin() * r);
                m.ink([0xF2554B, 0xFFFFFF][i % 2], PLAIN);
                let (top, a, b) = (vec3(0.0, 2.7, 0.0), at(i, 2.05, 1.5), at(i + 1, 2.05, 1.5));
                m.triangle([top, a, b], [Vec2::ZERO; 3]);
                m.triangle([top, b, a], [Vec2::ZERO; 3]);
            }
            m.ink(0x3E8BFF, PLAIN).block(vec3(0.9, 0.06, 1.5), vec3(2.1, 0.08, 0.9));
        }
        PropKind::Shell => {
            m.ink(0xFFD9C7, PLAIN).turned(vec3(0.0, 0.05, 0.0), vec3(1.0, 0.25, 0.0), 7, &[(0.0, 0.26), (0.2, 0.2), (0.5, 0.02)]);
            m.ink(0xF59E6C, PLAIN).cone(vec3(0.7, 0.0, 0.6), 0.1, 0.3, 5);
        }
        PropKind::Pumpkin => {
            m.ink(0xF08A24, PLAIN).ball(vec3(0.0, 0.32, 0.0), vec3(0.46, 0.36, 0.46), 9).ball(vec3(0.85, 0.2, 0.35), vec3(0.3, 0.24, 0.3), 9);
            m.ink(0x4C7A34, PLAIN).cylinder(vec3(0.0, 0.62, 0.0), vec3(0.06, 0.2, 0.0), 0.06, 5);
        }
        PropKind::DryBush => {
            for i in 0..7 {
                let angle = i as f32 * 0.9;
                m.ink(0xB08A4E, LEAF).turned(Vec3::ZERO, vec3(angle.cos() * 0.8, 0.9, angle.sin() * 0.8), 4, &[(0.0, 0.05), (0.8, 0.02)]);
            }
        }
        PropKind::Cactus => {
            m.ink(0x4E9A55, PLAIN).turned(-Vec3::Y * 0.4, Vec3::Y, 8, &[(0.0, 0.34), (3.2, 0.36), (3.5, 0.2), (3.55, 0.02)]);
            for (side, y) in [(1.0, 1.2), (-1.0, 1.7)] {
                m.cylinder(vec3(0.2 * side, y, 0.0), vec3(0.75 * side, 0.1, 0.0), 0.2, 7);
                m.turned(vec3(0.95 * side, y, 0.0), Vec3::Y, 7, &[(-0.1, 0.12), (0.1, 0.22), (1.0, 0.22), (1.2, 0.05)]);
            }
            m.ink(0xFF6FA0, PLAIN).cone(vec3(0.0, 3.1, 0.0), 0.25, 0.16, 6);
        }
        PropKind::Mesa => {
            for (y, r, h, c) in [(-1.0, 6.2, 4.4, 0xB5562F), (3.4, 5.2, 2.6, 0xCB6A3A), (6.0, 4.8, 3.0, 0xDE8247)] {
                let from = m.vertices.len();
                m.ink(c, PLAIN).turned(Vec3::Y * y, Vec3::Y, 11, &[(0.0, r), (h, r * 0.9)]).rough(from, 0.32);
            }
        }
        PropKind::Stone => {
            rock(&mut m, 0xFFFFFF, vec3(0.0, 0.5, 0.0), vec3(1.25, 0.95, 1.1));
            rock(&mut m, 0xE6E6E6, vec3(1.0, 0.2, 0.7), vec3(0.6, 0.45, 0.55));
            m.vertices.iter_mut().for_each(|v| v.material = GROUND);
        }
        PropKind::Lollipop => {
            m.ink(0xFFFFFF, PLAIN).cylinder(-Vec3::Y * 0.4, Vec3::Y * 3.6, 0.09, 7);
            for (i, r) in [1.3, 1.02, 0.74, 0.46, 0.2].into_iter().enumerate() {
                let thick = 0.32 + 0.05 * i as f32;
                m.ink([0xFF5D8F, 0xFFFFFF][i % 2], PLAIN).turned(vec3(-thick / 2.0, 4.1, 0.0), Vec3::X, 18, &[(0.0, r), (thick, r)]);
            }
        }
        PropKind::Cane => {
            let point = |t: f32| if t < 0.6 { vec3(0.0, t / 0.6 * 3.0 - 0.3, 0.0) } else { let a = (t - 0.6) / 0.4 * PI; vec3(0.75 - 0.75 * a.cos(), 2.7 + 0.75 * a.sin(), 0.0) };
            for i in 0..14 {
                let (a, b) = (point(i as f32 / 14.0), point((i + 1) as f32 / 14.0));
                m.ink([0xE8324A, 0xFFFFFF][i % 2], PLAIN).cylinder(a, (b - a) * 1.04, 0.2, 9);
            }
        }
        PropKind::Gumdrop => {
            m.ink(0xFFFFFF, LEAF).turned(-Vec3::Y * 0.2, Vec3::Y, 12, &[(0.0, 1.1), (0.7, 1.05), (1.4, 0.75), (1.75, 0.35), (1.8, 0.02)]);
        }
        PropKind::Cupcake => {
            m.ink(0x5FC9E8, PLAIN).turned(-Vec3::Y * 0.2, Vec3::Y, 14, &[(0.0, 0.9), (1.2, 1.3)]);
            m.ink(0xFFC2DC, PLAIN).turned(Vec3::Y, Vec3::Y, 12, &[(0.0, 1.45), (0.45, 1.4), (0.5, 1.05), (0.95, 0.98), (1.0, 0.65), (1.4, 0.5), (1.6, 0.02)]);
            m.ink(0xE8324A, PLAIN).ball(Vec3::Y * 2.75, Vec3::splat(0.26), 8);
        }
        PropKind::GiantTree => {
            m.ink(0x6A4A32, PLAIN).turned(-Vec3::Y, Vec3::Y, 9, &[(0.0, 1.5), (1.4, 0.95), (4.0, 0.7), (8.0, 0.55)]);
            for (p, s, c) in [(vec3(0.0, 8.6, 0.0), 2.9, 0x2F8A3E), (vec3(2.0, 7.4, 0.8), 2.0, 0x3C9C48), (vec3(-1.7, 7.7, -1.1), 2.1, 0x277A35), (vec3(-0.6, 7.2, 2.0), 1.7, 0x45A852)] {
                let from = m.vertices.len();
                m.ink(c, LEAF).ball(p, vec3(s, s * 0.6, s), 10).rough(from, 0.24);
            }
            for i in 0..5 {
                let angle = i as f32 * 1.3;
                m.ink(0x4F9A4A, LEAF).cylinder(vec3(angle.cos() * 1.9, 4.4 + (i % 3) as f32 * 0.5, angle.sin() * 1.9), Vec3::Y * 3.0, 0.05, 4);
            }
        }
        PropKind::Fern => {
            for i in 0..8 {
                let turn = Mat3::from_rotation_y(TAU * i as f32 / 8.0);
                m.ink([0x3C9C48, 0x56B558][i % 2], LEAF);
                let p = |x: f32, y: f32, z: f32| turn * vec3(x, y, z);
                let quad = [p(0.0, 0.0, 0.0), p(0.6, 0.75, 0.2), p(1.4, 0.55, 0.0), p(0.6, 0.72, -0.2)];
                m.quad(quad);
                m.quad([quad[0], quad[3], quad[2], quad[1]]);
            }
        }
        PropKind::Ruin => {
            for (i, c) in [0x9CA08C, 0x8D927D, 0xA7AB96, 0x8D927D].into_iter().enumerate() {
                let s = 6.4 - 1.5 * i as f32;
                m.ink(c, PLAIN).taper(Vec3::Y * (1.2 * i as f32 - 0.4), vec3(s, 1.6, s), 0.94);
            }
            m.ink(0x3A3F36, PLAIN).block(vec3(0.0, 4.9, 0.0), vec3(1.2, 0.9, 2.0));
            m.ink(0xB9BDA6, PLAIN).block(vec3(3.0, 1.0, 0.0), vec3(0.9, 3.0, 1.4));
        }
        PropKind::Pine => {
            m.ink(0x6A4A32, PLAIN).cylinder(-Vec3::Y * 0.4, Vec3::Y * 1.6, 0.22, 6);
            for (y, r, h) in [(0.9, 1.6, 1.9), (2.1, 1.25, 1.7), (3.2, 0.9, 1.6)] {
                // The renderer adds snow to the top of each part with the tint of the biome.
                m.ink(0x2F7A4B, LEAF).turned(Vec3::Y * y, Vec3::Y, 9, &[(0.0, r), (h * 0.55, r * 0.52)]);
                m.ink(0xFFFFFF, LEAF).turned(Vec3::Y * (y + h * 0.5), Vec3::Y, 9, &[(0.0, r * 0.56), (h * 0.5, 0.02)]);
            }
        }
        PropKind::Snowman => {
            m.ink(0xFFFFFF, PLAIN).ball(Vec3::Y * 0.7, Vec3::splat(0.95), 12).ball(Vec3::Y * 1.95, Vec3::splat(0.68), 12).ball(Vec3::Y * 2.9, Vec3::splat(0.46), 12);
            m.ink(0xFF8A1F, PLAIN).turned(vec3(0.4, 2.9, 0.0), Vec3::X, 6, &[(0.0, 0.09), (0.5, 0.01)]);
            m.ink(0x20232A, PLAIN).cylinder(Vec3::Y * 3.24, Vec3::Y * 0.06, 0.52, 10).cylinder(Vec3::Y * 3.28, Vec3::Y * 0.5, 0.33, 10);
            m.ink(0xE5484D, PLAIN).cylinder(Vec3::Y * 2.42, Vec3::Y * 0.18, 0.5, 10);
            for z in [-0.16, 0.16] {
                m.ink(0x20232A, PLAIN).ball(vec3(0.4, 3.05, z), Vec3::splat(0.06), 6);
            }
        }
        PropKind::Crystal => {
            for (p, h, r) in [(vec3(0.0, -0.2, 0.0), 2.6, 0.5), (vec3(0.6, -0.2, 0.3), 1.6, 0.36), (vec3(-0.5, -0.2, 0.4), 1.3, 0.3)] {
                let lean = vec3(p.x * 0.5, 1.0, p.z * 0.5);
                m.ink(0xFFFFFF, GLASS).turned(p, lean, 6, &[(0.0, r * 0.8), (h * 0.7, r), (h, 0.02)]);
            }
        }
        PropKind::Tower => {
            m.ink(0x39415C, WINDOWS).block(vec3(0.0, 8.0, 0.0), vec3(8.0, 17.0, 8.0)).block(vec3(0.0, 18.5, 0.0), vec3(5.6, 5.0, 5.6));
            m.ink(0x20253A, PLAIN).block(vec3(0.0, 16.6, 0.0), vec3(8.4, 0.4, 8.4)).cylinder(vec3(0.0, 21.0, 0.0), Vec3::Y * 4.0, 0.12, 5);
            m.ink(0xFF3B6B, GLOW).ball(vec3(0.0, 25.0, 0.0), Vec3::splat(0.26), 6);
            // The tint of the thing gives the color of the sign.
            m.ink(0xFFFFFF, SPARK).block(vec3(4.15, 7.0, 0.0), vec3(0.2, 5.0, 1.6)).block(vec3(-4.15, 9.0, 1.0), vec3(0.2, 3.0, 3.4));
            m.block(vec3(0.0, 5.0, 4.15), vec3(4.4, 1.5, 0.2)).block(vec3(1.0, 8.0, -4.15), vec3(1.6, 5.0, 0.2));
        }
        PropKind::Lamp => {
            m.ink(0x2B3042, PLAIN).cylinder(-Vec3::Y * 0.4, Vec3::Y * 5.4, 0.09, 6).block(vec3(0.6, 5.0, 0.0), vec3(1.4, 0.1, 0.16));
            m.ink(0xFFE9B0, GLOW).block(vec3(1.05, 4.9, 0.0), vec3(0.6, 0.12, 0.24));
        }
        PropKind::Spike => {
            for (p, h, r, c) in [(vec3(0.0, -0.5, 0.0), 5.2, 1.15, 0x3A2F33), (vec3(1.0, -0.4, 0.5), 2.8, 0.75, 0x463A3C), (vec3(-0.7, -0.4, 0.8), 2.0, 0.6, 0x2F272B)] {
                let from = m.vertices.len();
                m.ink(c, PLAIN).turned(p, vec3(p.x * 0.3, 1.0, p.z * 0.3), 7, &[(0.0, r), (h * 0.5, r * 0.6), (h, 0.03)]).rough(from, 0.12);
            }
        }
        PropKind::DeadTree => {
            m.ink(0x2B2326, PLAIN).turned(-Vec3::Y * 0.4, vec3(0.06, 1.0, 0.0), 6, &[(0.0, 0.3), (1.6, 0.2), (3.8, 0.05)]);
            for (y, x, z, l) in [(1.6, 1.0, 0.2, 1.5), (2.1, -0.9, 0.5, 1.3), (2.6, 0.3, -1.0, 1.1)] {
                m.turned(vec3(0.1, y, 0.0), vec3(x, 0.8, z), 5, &[(0.0, 0.11), (l, 0.02)]);
            }
        }
        PropKind::Ember => {
            rock(&mut m, 0x2F272B, vec3(0.0, 0.1, 0.0), vec3(0.5, 0.3, 0.45));
            m.ink(0xFF6A1F, GLOW).ball(vec3(0.1, 0.22, 0.05), vec3(0.24, 0.2, 0.2), 6);
        }
        PropKind::Crater => {
            m.ink(0xFFFFFF, GROUND).turned(-Vec3::Y * 0.1, Vec3::Y, 14, &[(0.0, 1.9), (0.4, 1.4), (0.42, 1.15), (0.14, 0.7)]);
        }
        PropKind::Dome => {
            m.ink(0xD9DEE6, METAL).turned(-Vec3::Y * 0.5, Vec3::Y, 16, &[(0.0, 3.5), (1.1, 3.4)]);
            m.ink(0xAFC9DE, GLASS).turned(Vec3::Y * 0.6, Vec3::Y, 12, &[(0.0, 3.3), (1.2, 2.95), (2.2, 2.1), (2.8, 1.0), (2.95, 0.05)]);
            m.ink(0xFFB020, GLOW).block(vec3(3.4, 0.55, 0.0), vec3(0.3, 1.1, 1.1));
            m.ink(0xD9DEE6, METAL).cylinder(vec3(3.0, 0.4, 0.0), Vec3::X * 1.6, 0.75, 10);
        }
        PropKind::Dish => {
            m.ink(0xD9DEE6, METAL).cylinder(-Vec3::Y * 0.4, Vec3::Y * 2.6, 0.16, 7);
            m.turned(vec3(0.0, 2.2, 0.0), vec3(0.6, 0.8, 0.0), 12, &[(0.0, 0.2), (0.25, 1.0), (0.6, 1.5), (0.5, 1.35), (0.3, 0.2)]);
            m.ink(0xFF3B6B, GLOW).ball(vec3(0.75, 3.2, 0.0), Vec3::splat(0.12), 6);
        }
    }
    m
}

/// The arch above the start line. The road has the width 2, and the arch grows with it.
pub fn arch(half_width: f32) -> Mesh {
    let (mut m, reach) = (Mesh::default(), half_width + 1.6);
    for z in [-reach, reach] {
        m.ink(0x2B2F38, PLAIN).block(vec3(0.0, 2.6, z), vec3(0.5, 7.2, 0.5));
        m.ink(0xFFC83D, PLAIN).block(vec3(0.0, 0.3, z), vec3(1.0, 1.2, 1.0));
    }
    let (from, half) = (m.vertices.len(), 0.8);
    m.ink(0xFFFFFF, BANNER);
    for x in [-0.32, 0.32f32] {
        let side = x.signum();
        let corner = |z: f32, y: f32| vec3(x, 5.5 + y, z * side);
        m.quad([corner(reach, -half), corner(-reach, -half), corner(-reach, half), corner(reach, half)]);
    }
    m.vertices[from..].iter_mut().for_each(|v| v.uv = vec2(v.position.z * 1.25, (v.position.y - 4.7) * 1.25));
    m.ink(0x2B2F38, PLAIN).block(vec3(0.0, 6.36, 0.0), vec3(0.7, 0.14, reach * 2.0)).block(vec3(0.0, 4.64, 0.0), vec3(0.7, 0.14, reach * 2.0));
    m
}

/// The trap on the road: an open ring with teeth.
pub fn trap() -> Mesh {
    let mut m = Mesh::default();
    m.ink(0x5B616B, METAL).cylinder(Vec3::Y * 0.04, Vec3::Y * 0.1, 0.45, 10);
    for i in 0..12 {
        let angle = TAU * i as f32 / 12.0;
        let p = vec3(angle.cos(), 0.06, angle.sin()) * vec3(1.15, 1.0, 1.15);
        let next = vec3((angle + TAU / 12.0).cos() * 1.15, 0.06, (angle + TAU / 12.0).sin() * 1.15);
        m.ink(0x8E95A0, METAL).cylinder(p, next - p, 0.09, 5);
        m.ink(0xE5484D, PLAIN).turned(p, vec3(-angle.cos() * 0.5, 1.0, -angle.sin() * 0.5), 5, &[(0.0, 0.13), (0.55, 0.01)]);
    }
    m
}

pub fn ball(material: f32) -> Mesh {
    let mut m = Mesh::default();
    m.ink(0xFFFFFF, material).ball(Vec3::ZERO, Vec3::ONE, 18);
    // Smooth normals make the ball round.
    m.vertices.iter_mut().for_each(|v| v.normal = v.position.normalize_or(Vec3::Y));
    m
}

/// A flat square on the ground from -1 to 1.
pub fn sheet(material: f32) -> Mesh {
    let mut m = Mesh::default();
    m.ink(0xFFFFFF, material).quad([vec3(-1.0, 0.0, 1.0), vec3(1.0, 0.0, 1.0), vec3(1.0, 0.0, -1.0), vec3(-1.0, 0.0, -1.0)]);
    m
}

/// A square that always looks at the camera. The shader puts it in the correct direction.
pub fn puff(material: f32) -> Mesh {
    sheet(material)
}
