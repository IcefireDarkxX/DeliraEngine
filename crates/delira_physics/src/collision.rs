use crate::body::{Body, BodyHandle};
use crate::shape::Shape;
use glam::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct ContactPoint {
    pub point: Vec3,
    pub penetration: f32,
}

#[derive(Debug, Clone)]
pub struct Manifold {
    pub body1: BodyHandle,
    pub body2: BodyHandle,
    pub normal: Vec3,
    pub points: Vec<ContactPoint>,
}

fn single(body1: BodyHandle, body2: BodyHandle, normal: Vec3, point: Vec3, penetration: f32) -> Manifold {
    Manifold {
        body1,
        body2,
        normal,
        points: vec![ContactPoint { point, penetration }],
    }
}

pub fn generate_manifolds(bodies: &[Body]) -> Vec<Manifold> {
    let mut manifolds = Vec::new();
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            if bodies[i].is_static && bodies[j].is_static {
                continue;
            }
            let (min1, max1) = bodies[i].aabb();
            let (min2, max2) = bodies[j].aabb();
            if max1.x < min2.x || max2.x < min1.x
                || max1.y < min2.y || max2.y < min1.y
                || max1.z < min2.z || max2.z < min1.z
            {
                continue;
            }
            let h1 = BodyHandle(i);
            let h2 = BodyHandle(j);
            manifolds.extend(collide(&bodies[i], h1, &bodies[j], h2));
        }
    }
    manifolds
}

pub fn collide(b1: &Body, h1: BodyHandle, b2: &Body, h2: BodyHandle) -> Vec<Manifold> {
    match (b1.shape, b2.shape) {
        (Shape::Ball { radius: r1 }, Shape::Ball { radius: r2 }) => {
            ball_ball(b1, h1, r1, b2, h2, r2).into_iter().collect()
        }
        (Shape::Ball { radius }, Shape::Box { .. }) => {
            ball_box(b1, h1, radius, b2, h2).into_iter().collect()
        }
        (Shape::Box { .. }, Shape::Ball { radius }) => {
            let mut result: Vec<Manifold> = ball_box(b2, h2, radius, b1, h1).into_iter().collect();
            for m in &mut result {
                std::mem::swap(&mut m.body1, &mut m.body2);
                m.normal = -m.normal;
            }
            result
        }
        (Shape::Box { .. }, Shape::Box { .. }) => box_box(b1, h1, b2, h2),
    }
}

fn ball_ball(b1: &Body, h1: BodyHandle, r1: f32, b2: &Body, h2: BodyHandle, r2: f32) -> Option<Manifold> {
    let delta = b2.position - b1.position;
    let dist = delta.length();
    if dist >= r1 + r2 {
        return None;
    }
    let normal = if dist > 1e-6 { delta / dist } else { Vec3::X };
    let penetration = r1 + r2 - dist;
    let point = b1.position + normal * (r1 - penetration * 0.5);
    Some(single(h1, h2, normal, point, penetration))
}

fn ball_box(ball: &Body, h_ball: BodyHandle, radius: f32, bbox: &Body, h_box: BodyHandle) -> Option<Manifold> {
    let Shape::Box { half_extents: he } = bbox.shape else {
        return None;
    };
    let q = bbox.rotation;
    let local = q.conjugate() * (ball.position - bbox.position);
    let closest = Vec3::new(
        local.x.clamp(-he.x, he.x),
        local.y.clamp(-he.y, he.y),
        local.z.clamp(-he.z, he.z),
    );
    let diff = local - closest;
    let dist = diff.length();
    let (normal_local, penetration, contact_local) = if dist > 1e-6 {
        if dist >= radius {
            return None;
        }
        (-diff / dist, radius - dist, closest)
    } else {
        let d = Vec3::new(he.x - local.x.abs(), he.y - local.y.abs(), he.z - local.z.abs());
        let (axis, min_d) = if d.x <= d.y && d.x <= d.z {
            (0, d.x)
        } else if d.y <= d.z {
            (1, d.y)
        } else {
            (2, d.z)
        };
        let sign = if local[axis] >= 0.0 { 1.0 } else { -1.0 };
        let mut outward = Vec3::ZERO;
        outward[axis] = sign;
        let mut face = local;
        face[axis] = sign * he[axis];
        (-outward, radius + min_d, face)
    };
    let normal_world = q * normal_local;
    let point = bbox.position + q * contact_local;
    Some(single(h_ball, h_box, normal_world, point, penetration))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BestAxis {
    FaceA(usize),
    FaceB(usize),
    Edge,
}

fn sat_obb(b1: &Body, b2: &Body) -> Option<(Vec3, f32, BestAxis)> {
    let (Shape::Box { half_extents: he1 }, Shape::Box { half_extents: he2 }) = (b1.shape, b2.shape)
    else {
        return None;
    };
    let axes1 = [
        b1.rotation * Vec3::X,
        b1.rotation * Vec3::Y,
        b1.rotation * Vec3::Z,
    ];
    let axes2 = [
        b2.rotation * Vec3::X,
        b2.rotation * Vec3::Y,
        b2.rotation * Vec3::Z,
    ];
    let diff = b2.position - b1.position;
    let h1 = [he1.x, he1.y, he1.z];
    let h2 = [he2.x, he2.y, he2.z];
    let mut best_pen = f32::INFINITY;
    let mut best_axis = Vec3::ZERO;
    let mut best_tag = BestAxis::Edge;
    let mut candidates: Vec<(Vec3, BestAxis)> = Vec::new();
    for (i, a) in axes1.iter().enumerate() {
        candidates.push((*a, BestAxis::FaceA(i)));
    }
    for (i, a) in axes2.iter().enumerate() {
        candidates.push((*a, BestAxis::FaceB(i)));
    }
    for a in &axes1 {
        for b in &axes2 {
            let cross = a.cross(*b);
            if cross.length_squared() > 1e-8 {
                candidates.push((cross, BestAxis::Edge));
            }
        }
    }
    for (candidate, tag) in candidates {
        let axis = candidate.normalize();
        let mut r1 = 0.0;
        let mut r2 = 0.0;
        for i in 0..3 {
            r1 += h1[i] * axis.dot(axes1[i]).abs();
            r2 += h2[i] * axis.dot(axes2[i]).abs();
        }
        let dist = diff.dot(axis).abs();
        let overlap = r1 + r2 - dist;
        if overlap < 0.0 {
            return None;
        }
        if overlap < best_pen {
            best_pen = overlap;
            best_axis = if diff.dot(axis) >= 0.0 { axis } else { -axis };
            best_tag = tag;
        }
    }
    Some((best_axis, best_pen, best_tag))
}

struct Face {
    normal: Vec3,
    center: Vec3,
    tangent1: Vec3,
    tangent2: Vec3,
    extent1: f32,
    extent2: f32,
    vertices: [Vec3; 4],
}

fn body_axes(body: &Body) -> [Vec3; 3] {
    [
        body.rotation * Vec3::X,
        body.rotation * Vec3::Y,
        body.rotation * Vec3::Z,
    ]
}

fn body_half_extents(body: &Body) -> [f32; 3] {
    match body.shape {
        Shape::Box { half_extents } => [half_extents.x, half_extents.y, half_extents.z],
        Shape::Ball { .. } => [0.0; 3],
    }
}

fn make_face(body: &Body, axis: usize, sign: f32) -> Face {
    let axes = body_axes(body);
    let he = body_half_extents(body);
    let normal = axes[axis] * sign;
    let center = body.position + normal * he[axis];
    let i1 = (axis + 1) % 3;
    let i2 = (axis + 2) % 3;
    let (t1, t2) = (axes[i1], axes[i2]);
    let (e1, e2) = (he[i1], he[i2]);
    let vertices = [
        center + t1 * e1 + t2 * e2,
        center + t1 * e1 - t2 * e2,
        center - t1 * e1 - t2 * e2,
        center - t1 * e1 + t2 * e2,
    ];
    Face {
        normal,
        center,
        tangent1: t1,
        tangent2: t2,
        extent1: e1,
        extent2: e2,
        vertices,
    }
}

fn incident_face(body: &Body, ref_normal: Vec3) -> Face {
    let mut best = make_face(body, 0, 1.0);
    let mut best_dot = f32::INFINITY;
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let face = make_face(body, axis, sign);
            let d = face.normal.dot(ref_normal);
            if d < best_dot {
                best_dot = d;
                best = face;
            }
        }
    }
    best
}

fn clip_polygon(poly: &[Vec3], plane_point: Vec3, plane_normal: Vec3) -> Vec<Vec3> {
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let current = poly[i];
        let next = poly[(i + 1) % poly.len()];
        let d_current = (current - plane_point).dot(plane_normal);
        let d_next = (next - plane_point).dot(plane_normal);
        if d_current >= 0.0 {
            out.push(current);
        }
        if (d_current >= 0.0) != (d_next >= 0.0) {
            let t = d_current / (d_current - d_next);
            out.push(current + (next - current) * t);
        }
    }
    out
}

fn support_vertex(body: &Body, dir: Vec3) -> Vec3 {
    body.vertices_world()
        .map(|verts| {
            verts
                .into_iter()
                .max_by(|a, b| a.dot(dir).total_cmp(&b.dot(dir)))
                .unwrap_or(body.position)
        })
        .unwrap_or(body.position)
}

fn box_box(b1: &Body, h1: BodyHandle, b2: &Body, h2: BodyHandle) -> Vec<Manifold> {
    let Some((normal, penetration, best)) = sat_obb(b1, b2) else {
        return Vec::new();
    };
    let (ref_face, inc_face) = match best {
        BestAxis::FaceA(axis) => {
            let sign = if body_axes(b1)[axis].dot(normal) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let reference = make_face(b1, axis, sign);
            let incident = incident_face(b2, reference.normal);
            (reference, incident)
        }
        BestAxis::FaceB(axis) => {
            let ref_normal = -normal;
            let sign = if body_axes(b2)[axis].dot(ref_normal) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let reference = make_face(b2, axis, sign);
            let incident = incident_face(b1, reference.normal);
            (reference, incident)
        }
        BestAxis::Edge => {
            let pa = support_vertex(b1, normal);
            let pb = support_vertex(b2, -normal);
            return vec![single(
                h1,
                h2,
                normal,
                (pa + pb) * 0.5,
                penetration,
            )];
        }
    };
    let mut poly: Vec<Vec3> = inc_face.vertices.to_vec();
    for (tangent, extent) in [
        (ref_face.tangent1, ref_face.extent1),
        (ref_face.tangent2, ref_face.extent2),
    ] {
        for sign in [-1.0, 1.0] {
            let plane_point = ref_face.center + tangent * (sign * extent);
            let plane_normal = tangent * (-sign);
            poly = clip_polygon(&poly, plane_point, plane_normal);
            if poly.is_empty() {
                break;
            }
        }
    }
    let mut points = Vec::new();
    for p in &poly {
        let separation = (p - ref_face.center).dot(ref_face.normal);
        if separation <= 0.01 {
            points.push(ContactPoint {
                point: *p,
                penetration: (-separation).max(0.0),
            });
        }
    }
    if points.is_empty() {
        points.push(ContactPoint {
            point: (b1.position + b2.position) * 0.5,
            penetration,
        });
    }
    vec![Manifold {
        body1: h1,
        body2: h2,
        normal,
        points,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::BodyParams;

    fn body(shape: Shape, position: Vec3) -> Body {
        Body::new(BodyParams {
            shape,
            position,
            ..Default::default()
        })
    }

    #[test]
    fn balls_collide_when_overlapping() {
        let b1 = body(Shape::Ball { radius: 1.0 }, Vec3::ZERO);
        let b2 = body(Shape::Ball { radius: 1.0 }, Vec3::new(1.5, 0.0, 0.0));
        let m = collide(&b1, BodyHandle(0), &b2, BodyHandle(1));
        assert_eq!(m.len(), 1);
        assert!((m[0].normal - Vec3::X).length() < 1e-5);
        assert!((m[0].points[0].penetration - 0.5).abs() < 1e-5);
    }

    #[test]
    fn balls_far_apart_do_not_collide() {
        let b1 = body(Shape::Ball { radius: 1.0 }, Vec3::ZERO);
        let b2 = body(Shape::Ball { radius: 1.0 }, Vec3::new(5.0, 0.0, 0.0));
        assert!(collide(&b1, BodyHandle(0), &b2, BodyHandle(1)).is_empty());
    }

    #[test]
    fn ball_resting_on_box_generates_up_normal() {
        let ground = body(
            Shape::Box {
                half_extents: Vec3::new(10.0, 0.5, 10.0),
            },
            Vec3::new(0.0, -0.5, 0.0),
        );
        let ball = body(Shape::Ball { radius: 0.5 }, Vec3::new(0.0, 0.4, 0.0));
        let m = collide(&ball, BodyHandle(0), &ground, BodyHandle(1));
        assert_eq!(m.len(), 1);
        assert!((m[0].normal + Vec3::Y).length() < 1e-5);
        assert!((m[0].points[0].penetration - 0.1).abs() < 1e-5);
    }

    #[test]
    fn box_on_ground_generates_contacts() {
        let ground = Body::new(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::new(50.0, 0.5, 50.0),
            },
            position: Vec3::new(0.0, -0.5, 0.0),
            is_static: true,
            ..Default::default()
        });
        let bbox = body(
            Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            Vec3::new(0.0, 0.45, 0.0),
        );
        let m = collide(&bbox, BodyHandle(0), &ground, BodyHandle(1));
        assert!(!m.is_empty());
        for manifold in &m {
            assert!((manifold.normal + Vec3::Y).length() < 1e-4);
            assert!(manifold.points[0].penetration >= -1e-6);
        }
    }
}
