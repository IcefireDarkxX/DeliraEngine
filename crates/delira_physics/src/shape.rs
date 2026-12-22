use glam::Vec3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Ball { radius: f32 },
    Box { half_extents: Vec3 },
}

impl Shape {
    pub fn volume(&self) -> f32 {
        match *self {
            Shape::Ball { radius } => 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3),
            Shape::Box { half_extents } => 8.0 * half_extents.x * half_extents.y * half_extents.z,
        }
    }

    pub fn inertia_diagonal(&self, mass: f32) -> Vec3 {
        match *self {
            Shape::Ball { radius } => {
                let i = 2.0 / 5.0 * mass * radius * radius;
                Vec3::splat(i)
            }
            Shape::Box { half_extents } => {
                let (hx, hy, hz) = (half_extents.x, half_extents.y, half_extents.z);
                Vec3::new(
                    mass / 3.0 * (hy * hy + hz * hz),
                    mass / 3.0 * (hx * hx + hz * hz),
                    mass / 3.0 * (hx * hx + hy * hy),
                )
            }
        }
    }

    pub fn local_vertices(&self) -> Option<[Vec3; 8]> {
        match *self {
            Shape::Ball { .. } => None,
            Shape::Box { half_extents } => {
                let (hx, hy, hz) = (half_extents.x, half_extents.y, half_extents.z);
                let mut out = [Vec3::ZERO; 8];
                let mut i = 0;
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            out[i] = Vec3::new(sx * hx, sy * hy, sz * hz);
                            i += 1;
                        }
                    }
                }
                Some(out)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_volume_and_inertia() {
        let shape = Shape::Box {
            half_extents: Vec3::splat(1.0),
        };
        assert!((shape.volume() - 8.0).abs() < 1e-5);
        let inertia = shape.inertia_diagonal(12.0);
        let expected = 12.0 / 3.0 * 2.0;
        assert!(inertia.abs_diff_eq(Vec3::splat(expected), 1e-4));
    }

    #[test]
    fn ball_volume() {
        let shape = Shape::Ball { radius: 1.0 };
        let expected = 4.0 / 3.0 * std::f32::consts::PI;
        assert!((shape.volume() - expected).abs() < 1e-5);
    }
}
