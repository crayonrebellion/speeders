//! The ground around the road, and the things that stand on it.

use crate::{Biome, Course, Random, Track, Vec2, smoothstep};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PropKind {
    Tree,
    Bush,
    Flowers,
    Windmill,
    Palm,
    Umbrella,
    Shell,
    OrangeTree,
    RedTree,
    Pumpkin,
    Cactus,
    Mesa,
    Stone,
    DryBush,
    Lollipop,
    Cane,
    Gumdrop,
    Cupcake,
    GiantTree,
    Fern,
    Ruin,
    Pine,
    Snowman,
    Crystal,
    Tower,
    House,
    Lamp,
    Spike,
    DeadTree,
    Ember,
    Crater,
    Dome,
    Dish,
}

/// How a biome uses one kind of thing.
struct Rule {
    kind: PropKind,
    /// The probability in comparison to the other kinds.
    weight: f32,
    size: (f32, f32),
    /// The smallest distance to the edge of the road.
    distance: f32,
}

const fn rule(kind: PropKind, weight: f32, size: (f32, f32), distance: f32) -> Rule {
    Rule { kind, weight, size, distance }
}

impl PropKind {
    /// The radius that stops a car, for the size 1. A car can drive over the small things.
    pub fn radius(self) -> f32 {
        use PropKind::*;
        match self {
            Bush | Flowers | Shell | DryBush | Fern | Ember | Crater | Pumpkin => 0.0,
            Tree | OrangeTree | RedTree | Pine | DeadTree => 0.55,
            Palm | Umbrella | Cactus | Lollipop | Cane | Lamp => 0.4,
            Windmill | Snowman | Gumdrop | Crystal | Spike | Dish => 1.1,
            Stone | Cupcake | GiantTree => 1.3,
            Ruin | House | Dome => 3.6,
            Mesa | Tower => 5.0,
        }
    }
}

/// The large things, and the small things that can stand near the road.
fn rules(biome: Biome) -> (&'static [Rule], &'static [Rule]) {
    use PropKind::*;
    match biome {
        Biome::Meadow => (
            const { &[rule(Tree, 10.0, (0.8, 1.4), 7.0), rule(Bush, 3.0, (0.8, 1.4), 5.0), rule(Windmill, 0.35, (1.0, 1.3), 18.0), rule(House, 0.25, (0.8, 1.0), 16.0)] },
            const { &[rule(Flowers, 8.0, (0.7, 1.2), 1.6), rule(Bush, 1.0, (0.5, 0.8), 3.0)] },
        ),
        Biome::Beach => (
            const { &[rule(Palm, 8.0, (0.9, 1.4), 5.0), rule(Umbrella, 2.5, (0.9, 1.2), 6.0), rule(Stone, 1.0, (0.6, 1.3), 9.0)] },
            const { &[rule(Shell, 3.0, (0.7, 1.3), 1.6), rule(DryBush, 1.0, (0.5, 0.9), 3.0)] },
        ),
        Biome::Autumn => (
            const { &[rule(OrangeTree, 8.0, (0.9, 1.5), 5.5), rule(RedTree, 6.0, (0.9, 1.5), 5.5), rule(Pine, 3.0, (0.9, 1.4), 7.0), rule(Stone, 0.8, (0.5, 1.0), 6.0)] },
            const { &[rule(Pumpkin, 1.4, (0.7, 1.3), 1.8), rule(DryBush, 3.0, (0.5, 1.0), 2.0)] },
        ),
        Biome::Desert => (
            const { &[rule(Cactus, 6.0, (0.8, 1.5), 5.0), rule(Stone, 4.0, (0.7, 2.0), 7.0), rule(Mesa, 0.9, (0.8, 1.9), 20.0)] },
            const { &[rule(DryBush, 3.0, (0.5, 1.1), 1.8), rule(Shell, 0.4, (0.6, 0.9), 2.0)] },
        ),
        Biome::Candy => (
            const { &[rule(Lollipop, 6.0, (0.9, 1.6), 5.0), rule(Cane, 4.0, (0.9, 1.6), 5.0), rule(Gumdrop, 3.0, (0.7, 1.8), 6.0), rule(Cupcake, 1.5, (0.9, 2.2), 9.0)] },
            const { &[rule(Gumdrop, 2.0, (0.18, 0.4), 1.8), rule(Flowers, 1.0, (0.7, 1.1), 1.8)] },
        ),
        Biome::Jungle => (
            const { &[rule(GiantTree, 4.0, (0.8, 1.4), 7.5), rule(Palm, 7.0, (0.9, 1.6), 4.5), rule(Fern, 6.0, (1.0, 1.9), 4.0), rule(Ruin, 0.5, (0.8, 1.1), 15.0)] },
            const { &[rule(Fern, 6.0, (0.5, 1.0), 1.6), rule(Flowers, 1.0, (0.8, 1.3), 1.6)] },
        ),
        Biome::Snow => (
            const { &[rule(Pine, 10.0, (0.9, 1.7), 5.5), rule(Snowman, 0.7, (0.9, 1.2), 5.0), rule(Crystal, 1.6, (0.6, 1.4), 7.0), rule(Stone, 1.2, (0.6, 1.4), 7.0)] },
            const { &[rule(Crystal, 0.5, (0.18, 0.3), 2.0)] },
        ),
        Biome::City => (
            const { &[rule(Tower, 7.0, (0.8, 1.2), 12.0), rule(House, 3.0, (0.8, 1.1), 10.0), rule(Lamp, 2.5, (1.0, 1.1), 4.0)] },
            const { &[rule(Lamp, 1.0, (0.9, 1.0), 2.2)] },
        ),
        Biome::Volcano => (
            const { &[rule(Spike, 7.0, (0.7, 2.0), 6.0), rule(DeadTree, 3.5, (0.9, 1.4), 5.0), rule(Stone, 2.0, (0.7, 1.8), 7.0)] },
            const { &[rule(Ember, 3.0, (0.6, 1.3), 1.8)] },
        ),
        Biome::Moon => (
            const { &[rule(Stone, 4.0, (0.6, 1.9), 7.0), rule(Dome, 0.7, (0.8, 1.3), 13.0), rule(Dish, 0.7, (0.9, 1.3), 9.0), rule(Crystal, 1.8, (0.6, 1.5), 7.0)] },
            const { &[rule(Crater, 1.6, (0.6, 1.8), 3.2)] },
        ),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: PropKind,
    pub position: Vec2,
    pub height: f32,
    pub size: f32,
    pub angle: f32,
    /// A random value from 0 to 1 for the color.
    pub tint: f32,
}

impl Prop {
    pub fn radius(&self) -> f32 {
        self.kind.radius() * self.size
    }
}

/// The land goes this far past the road.
const MARGIN: f32 = 130.0;
/// The size of one cell of the table with the distances to the road.
const CELL: f32 = 4.0;
/// The size of one cell of the table with the solid things.
const BLOCK: f32 = 16.0;

#[derive(Clone, Debug)]
pub struct Land {
    pub biome: Biome,
    pub low: Vec2,
    pub high: Vec2,
    pub props: Vec<Prop>,
    hills: f32,
    phase: [f32; 6],
    seed: u64,
    columns: usize,
    distances: Vec<f32>,
    blocks: Vec<Vec<u32>>,
    block_columns: usize,
}

impl Land {
    pub fn new(course: &Course, track: &Track) -> Self {
        let mut random = Random::new(course.seed ^ 0xA5A5);
        let (low, high) = track.bounds();
        let (low, high) = (low - MARGIN, high + MARGIN);
        let columns = ((high.x - low.x) / CELL) as usize + 2;
        let rows = ((high.y - low.y) / CELL) as usize + 2;
        let distances = (0..columns * rows)
            .map(|i| {
                let p = low + Vec2::new((i % columns) as f32, (i / columns) as f32) * CELL;
                track.samples.iter().step_by(2).map(|s| s.position.distance_squared(p)).fold(f32::MAX, f32::min).sqrt() - track.half_width
            })
            .collect();
        let block_columns = ((high.x - low.x) / BLOCK) as usize + 1;
        let block_rows = ((high.y - low.y) / BLOCK) as usize + 1;
        let mut land = Self {
            biome: course.biome,
            low,
            high,
            props: vec![],
            hills: course.hills,
            phase: std::array::from_fn(|_| random.between(0.0..=TAU)),
            seed: course.seed,
            columns,
            distances,
            blocks: vec![vec![]; block_columns * block_rows],
            block_columns,
        };
        let (large, small) = rules(course.biome);
        let density = if matches!(course.biome, Biome::Desert | Biome::Beach | Biome::Moon) { 0.3 } else { 0.55 };
        land.fill(large, if course.biome == Biome::City { 17.0 } else { 9.5 }, density, 95.0, &mut random);
        land.fill(small, 6.0, 0.5, 13.0, &mut random);
        for (i, prop) in land.props.iter().enumerate().filter(|(_, p)| p.radius() > 0.0) {
            let block = ((prop.position - low) / BLOCK).as_uvec2();
            land.blocks[block.y as usize * block_columns + block.x as usize].push(i as u32);
        }
        land
    }

    /// Puts things on a grid, and moves each of them by a random distance.
    fn fill(&mut self, rules: &[Rule], cell: f32, density: f32, reach: f32, random: &mut Random) {
        let total: f32 = rules.iter().map(|r| r.weight).sum();
        let counts = ((self.high - self.low - cell) / cell).as_uvec2();
        for i in 0..counts.x * counts.y {
            let corner = self.low + Vec2::new((i % counts.x) as f32, (i / counts.x) as f32) * cell;
            let position = corner + Vec2::new(random.between(0.1..=0.9), random.between(0.1..=0.9)) * cell;
            let (mut pick, chance) = (random.between(0.0..=total), random.between(0.0..=1.0));
            let (part, angle, tint) = (random.between(0.0..=1.0), random.between(0.0..=TAU), random.between(0.0..=1.0));
            let rule = rules.iter().find(|r| { pick -= r.weight; pick <= 0.0 }).unwrap_or(&rules[0]);
            let size = rule.size.0 + (rule.size.1 - rule.size.0) * part;
            let edge = self.edge(position);
            let height = self.height(position, edge);
            let is_dry = self.biome.water().is_none_or(|water| height > water + 0.35);
            if chance < density && edge > rule.distance + rule.kind.radius() * size && edge < reach && is_dry {
                // The buildings of the city stand parallel to each other.
                let angle = if self.biome == Biome::City { (angle / TAU * 4.0).floor() * TAU / 4.0 } else { angle };
                self.props.push(Prop { kind: rule.kind, position, height, size, angle, tint });
            }
        }
    }

    /// The distance from a point to the edge of the road. It is negative on the road.
    pub fn edge(&self, position: Vec2) -> f32 {
        let place = ((position - self.low) / CELL).max(Vec2::ZERO);
        let rows = self.distances.len() / self.columns;
        let (x, y) = ((place.x as usize).min(self.columns - 2), (place.y as usize).min(rows - 2));
        let part = (place - Vec2::new(x as f32, y as f32)).min(Vec2::ONE);
        let at = |x: usize, y: usize| self.distances[y * self.columns + x];
        let top = at(x, y) + (at(x + 1, y) - at(x, y)) * part.x;
        let bottom = at(x, y + 1) + (at(x + 1, y + 1) - at(x, y + 1)) * part.x;
        top + (bottom - top) * part.y
    }

    /// The soft hills that also carry the road. They are wide, so the road stays smooth.
    fn base(&self, p: Vec2) -> f32 {
        let [a, b, c, d, e, f] = self.phase;
        let wave = (p.x * 0.036 + a).sin() * (p.y * 0.031 + b).cos() + 0.6 * (p.x * 0.021 - p.y * 0.043 + c).sin() + 0.4 * (p.x * 0.058 + p.y * 0.027 + d).sin() * (p.y * 0.012 + e + f).cos();
        1.8 + self.hills * (1.0 + wave * 0.5)
    }

    /// The height of the ground at a point. `edge` is the distance to the edge of the road.
    pub fn height(&self, position: Vec2, edge: f32) -> f32 {
        let base = self.base(position);
        if edge <= 3.0 {
            return base;
        }
        let rise = smoothstep(3.0, 42.0, edge);
        let (wide, fine) = (self.noise(position / 48.0), self.noise(position / 17.0 + 40.0));
        base + match self.biome {
            Biome::Meadow => rise * (wide * 13.0 - 6.5 + fine * 1.5),
            Biome::Beach => rise * (wide * 13.0 - 9.5),
            Biome::Autumn => rise * (wide * 15.0 - 3.0 + fine * 2.0),
            Biome::Desert => rise * ((wide * 4.0).floor() * 3.0 + fine * 2.0 - 2.0),
            Biome::Candy => rise * (wide * 14.0 - 3.0),
            Biome::Jungle => rise * (wide * 18.0 - 9.0 + fine * 2.0),
            Biome::Snow => rise * (wide * 24.0 - 3.0 + fine * 5.0),
            Biome::City => 0.0,
            Biome::Volcano => rise * (wide * 24.0 - 13.0 + fine * 5.0),
            Biome::Moon => rise * (wide * 11.0 - 4.0 + fine * 2.0),
        }
    }

    /// Smooth random values from 0 to 1. The distance between two independent values is 1.
    fn noise(&self, p: Vec2) -> f32 {
        let (cell, part) = (p.floor(), p - p.floor());
        let part = part * part * (3.0 - 2.0 * part);
        let at = |x: f32, y: f32| {
            let key = (cell.x + x) as i64 as u64 ^ ((cell.y + y) as i64 as u64).rotate_left(32) ^ self.seed.rotate_left(17);
            (Random::new(key).number() >> 40) as f32 / (1u64 << 24) as f32
        };
        let top = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * part.x;
        let bottom = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * part.x;
        top + (bottom - top) * part.y
    }

    /// The change of the height in one meter to the right and down on the map.
    pub fn slope(&self, position: Vec2, edge: f32) -> Vec2 {
        let step = 0.6;
        let at = |offset: Vec2| self.height(position + offset, edge);
        Vec2::new(at(Vec2::X * step) - at(Vec2::X * -step), at(Vec2::Y * step) - at(Vec2::Y * -step)) / (2.0 * step)
    }

    /// Finds a solid thing that touches a circle.
    pub fn hit(&self, position: Vec2, radius: f32) -> Option<&Prop> {
        let place = (position - self.low) / BLOCK;
        let rows = (self.blocks.len() / self.block_columns) as i32;
        let (column, row) = (place.x.floor() as i32, place.y.floor() as i32);
        let near = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (column + x, row + y)));
        near.filter(|(x, y)| (0..self.block_columns as i32).contains(x) && (0..rows).contains(y))
            .flat_map(|(x, y)| &self.blocks[y as usize * self.block_columns + x as usize])
            .map(|i| &self.props[*i as usize])
            .find(|p| p.position.distance_squared(position) < (p.radius() + radius).powi(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RaceId;

    #[test]
    fn the_road_is_free_and_dry() {
        for id in RaceId::all().step_by(3) {
            let course = id.course();
            let track = Track::new(&course);
            let land = Land::new(&course, &track);
            assert!(land.props.len() > 100, "{id:?} has only {} things", land.props.len());
            for sample in &track.samples {
                for side in [-track.half_width, 0.0, track.half_width] {
                    let p = sample.position + sample.direction.perp() * side;
                    assert!(land.hit(p, 1.4).is_none(), "A thing stands on the road of {id:?}.");
                    assert!(course.biome.water().is_none_or(|w| land.height(p, -1.0) > w + 0.2), "The road of {id:?} is under water.");
                }
            }
        }
    }
}
