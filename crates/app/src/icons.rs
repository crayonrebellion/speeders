//! The small pictures of the menus. The fonts have no such signs, so the game draws them.

use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, pos2, vec2};
use speeders_rules::Power;
use std::f32::consts::{PI, TAU};

/// Draws in a square from -1 to 1 around a center.
pub struct Pen<'a> {
    pub painter: &'a Painter,
    pub center: Pos2,
    pub size: f32,
    pub color: Color32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + vec2(x, y) * self.size
    }

    fn line(&self, points: &[(f32, f32)], width: f32) {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| self.at(*x, *y)).collect();
        // Round ends make short lines look clean.
        for p in [points[0], points[points.len() - 1]] {
            self.painter.circle_filled(p, width * self.size / 2.0, self.color);
        }
        self.painter.add(Shape::line(points, Stroke::new(width * self.size, self.color)));
    }

    /// The corners must make a shape without bends to the inside.
    fn solid(&self, points: &[(f32, f32)]) {
        self.painter.add(Shape::convex_polygon(points.iter().map(|(x, y)| self.at(*x, *y)).collect(), self.color, Stroke::NONE));
    }

    fn dot(&self, x: f32, y: f32, radius: f32) {
        self.painter.circle_filled(self.at(x, y), radius * self.size, self.color);
    }

    fn ring(&self, x: f32, y: f32, radius: f32, width: f32) {
        self.painter.circle_stroke(self.at(x, y), radius * self.size, Stroke::new(width * self.size, self.color));
    }

    pub fn gear(&self, hole: Color32) {
        for i in 0..8 {
            let turn = |v: Vec2| egui::emath::Rot2::from_angle(TAU * i as f32 / 8.0) * v;
            let corners = [vec2(-0.2, -0.95), vec2(0.2, -0.95), vec2(0.27, -0.6), vec2(-0.27, -0.6)].map(|v| self.center + turn(v) * self.size);
            self.painter.add(Shape::convex_polygon(corners.to_vec(), self.color, Stroke::NONE));
        }
        self.dot(0.0, 0.0, 0.7);
        self.painter.circle_filled(self.center, self.size * 0.3, hole);
    }

    /// An arrow in one of the four directions.
    pub fn arrow(&self, way: Vec2) {
        let side = way.rot90();
        let point = |a: f32, b: f32| { let v = way * a + side * b; (v.x, v.y) };
        self.line(&[point(-0.7, 0.0), point(0.6, 0.0)], 0.24);
        self.line(&[point(0.05, 0.6), point(0.7, 0.0), point(0.05, -0.6)], 0.24);
    }

    /// A simple triangle for the buttons that go to the left or to the right.
    pub fn triangle(&self, way: f32) {
        self.solid(&[(0.6 * way, 0.0), (-0.4 * way, -0.7), (-0.4 * way, 0.7)]);
    }

    pub fn check(&self) {
        self.line(&[(-0.65, 0.05), (-0.2, 0.5), (0.7, -0.5)], 0.28);
    }

    pub fn lock(&self) {
        self.solid(&[(-0.6, -0.05), (0.6, -0.05), (0.6, 0.8), (-0.6, 0.8)]);
        let arc: Vec<(f32, f32)> = (0..=10).map(|i| PI + PI * i as f32 / 10.0).map(|a| (a.cos() * 0.38, a.sin() * 0.45 - 0.3)).collect();
        self.line(&arc, 0.2);
        self.line(&[(-0.38, -0.3), (-0.38, 0.1)], 0.2);
        self.line(&[(0.38, -0.3), (0.38, 0.1)], 0.2);
    }

    pub fn cup(&self) {
        self.solid(&[(-0.5, -0.8), (0.5, -0.8), (0.42, -0.1), (0.18, 0.2), (-0.18, 0.2), (-0.42, -0.1)]);
        self.ring(-0.55, -0.45, 0.24, 0.13);
        self.ring(0.55, -0.45, 0.24, 0.13);
        self.solid(&[(-0.1, 0.1), (0.1, 0.1), (0.1, 0.6), (-0.1, 0.6)]);
        self.solid(&[(-0.42, 0.55), (0.42, 0.55), (0.5, 0.85), (-0.5, 0.85)]);
    }

    pub fn power(&self, power: Power) {
        match power {
            Power::Ice => {
                for i in 0..3 {
                    let way = Vec2::angled(PI * i as f32 / 3.0 + PI / 2.0);
                    self.line(&[(way.x * 0.85, way.y * 0.85), (-way.x * 0.85, -way.y * 0.85)], 0.15);
                    for sign in [-1.0, 1.0] {
                        let base = way * 0.5 * sign;
                        for turn in [-0.7, 0.7] {
                            let tip = base + Vec2::angled(way.angle() + turn) * 0.32 * sign;
                            self.line(&[(base.x, base.y), (tip.x, tip.y)], 0.12);
                        }
                    }
                }
            }
            Power::Oil => {
                self.dot(0.0, 0.25, 0.52);
                self.solid(&[(0.0, -0.9), (0.46, 0.02), (-0.46, 0.02)]);
            }
            Power::Trap => {
                let arc: Vec<(f32, f32)> = (0..=12).map(|i| PI * i as f32 / 12.0).map(|a| (a.cos() * 0.8, a.sin() * 0.75 - 0.05)).collect();
                self.line(&arc, 0.2);
                for x in [-0.5, 0.0, 0.5f32] {
                    let base = 0.68 - x.abs() * 0.45;
                    self.solid(&[(x - 0.17, base), (x + 0.17, base), (x * 0.8, base - 0.75)]);
                }
            }
            Power::Smoke => {
                for (x, y, r) in [(-0.45, 0.2, 0.4), (0.45, 0.22, 0.38), (0.0, -0.2, 0.5), (0.0, 0.3, 0.42)] {
                    self.dot(x, y, r);
                }
            }
            Power::Balloon => {
                self.dot(0.0, -0.18, 0.62);
                self.solid(&[(-0.34, 0.3), (0.34, 0.3), (0.0, 0.62)]);
                self.solid(&[(0.0, 0.5), (0.2, 0.85), (-0.2, 0.85)]);
            }
            Power::Lightning => {
                self.solid(&[(0.25, -0.95), (-0.55, 0.15), (0.02, 0.15)]);
                self.solid(&[(-0.25, 0.95), (0.55, -0.15), (-0.02, -0.15)]);
            }
            Power::Turbo => {
                for x in [-0.75, -0.2, 0.35] {
                    self.line(&[(x, -0.55), (x + 0.42, 0.0), (x, 0.55)], 0.22);
                }
            }
            Power::Shield => self.solid(&[(0.0, -0.9), (0.72, -0.62), (0.68, 0.1), (0.38, 0.6), (0.0, 0.92), (-0.38, 0.6), (-0.68, 0.1), (-0.72, -0.62)]),
        }
    }
}

pub fn pen(painter: &Painter, center: Pos2, size: f32, color: Color32) -> Pen<'_> {
    Pen { painter, center: pos2(center.x, center.y), size, color }
}
