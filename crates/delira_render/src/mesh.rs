use glam::Vec3;
use std::collections::HashMap;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

impl Vertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum ObjError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("obj parse error at line {line}: {message}")]
    Parse { line: usize, message: String },
}

impl Mesh {
    pub fn cube() -> Mesh {
        let faces = [
            ([0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]),
            ([0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]]),
            ([1.0, 0.0, 0.0], [[1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0]]),
            ([-1.0, 0.0, 0.0], [[-1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]]),
            ([0.0, 1.0, 0.0], [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]]),
            ([0.0, -1.0, 0.0], [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]]),
        ];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (normal, positions) in faces {
            let base = vertices.len() as u32;
            for i in 0..4 {
                vertices.push(Vertex {
                    position: positions[i],
                    normal,
                    uv: uvs[i],
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        Mesh { vertices, indices }
    }

    pub fn uv_sphere(radius: f32, segments: usize, rings: usize) -> Mesh {
        let segments = segments.max(3);
        let rings = rings.max(2);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for ring in 0..=rings {
            let theta = ring as f32 / rings as f32 * std::f32::consts::PI;
            for seg in 0..=segments {
                let phi = seg as f32 / segments as f32 * 2.0 * std::f32::consts::PI;
                let normal = Vec3::new(
                    theta.sin() * phi.cos(),
                    theta.cos(),
                    theta.sin() * phi.sin(),
                );
                vertices.push(Vertex {
                    position: (normal * radius).to_array(),
                    normal: normal.to_array(),
                    uv: [seg as f32 / segments as f32, ring as f32 / rings as f32],
                });
            }
        }
        let stride = segments + 1;
        for ring in 0..rings {
            for seg in 0..segments {
                let a = (ring * stride + seg) as u32;
                let b = a + stride as u32;
                indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        Mesh { vertices, indices }
    }

    pub fn load_obj(path: &str) -> Result<Mesh, ObjError> {
        let source = std::fs::read_to_string(path)?;
        Self::parse_obj(&source)
    }

    pub fn parse_obj(source: &str) -> Result<Mesh, ObjError> {
        let mut positions: Vec<Vec3> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        let mut faces: Vec<Vec<(i64, i64, i64)>> = Vec::new();
        let mut has_normals = false;
        for (line_index, line) in source.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            let parse_error = |message: String| ObjError::Parse {
                line: line_index + 1,
                message,
            };
            match parts[0] {
                "v" => {
                    if parts.len() < 4 {
                        return Err(parse_error("vertex needs 3 coordinates".into()));
                    }
                    positions.push(Vec3::new(
                        parts[1].parse().map_err(|_| parse_error("bad x".into()))?,
                        parts[2].parse().map_err(|_| parse_error("bad y".into()))?,
                        parts[3].parse().map_err(|_| parse_error("bad z".into()))?,
                    ));
                }
                "vn" => {
                    if parts.len() < 4 {
                        return Err(parse_error("normal needs 3 coordinates".into()));
                    }
                    has_normals = true;
                    normals.push(Vec3::new(
                        parts[1].parse().map_err(|_| parse_error("bad x".into()))?,
                        parts[2].parse().map_err(|_| parse_error("bad y".into()))?,
                        parts[3].parse().map_err(|_| parse_error("bad z".into()))?,
                    ));
                }
                "vt" => {
                    if parts.len() < 3 {
                        return Err(parse_error("uv needs 2 coordinates".into()));
                    }
                    uvs.push([
                        parts[1].parse().map_err(|_| parse_error("bad u".into()))?,
                        parts[2].parse().map_err(|_| parse_error("bad v".into()))?,
                    ]);
                }
                "f" => {
                    let mut face = Vec::new();
                    for part in &parts[1..] {
                        let refs: Vec<&str> = part.split('/').collect();
                        let parse_index = |s: &str| -> Result<i64, ObjError> {
                            if s.is_empty() {
                                Ok(0)
                            } else {
                                s.parse::<i64>()
                                    .map_err(|_| parse_error(format!("bad index '{s}'")))
                            }
                        };
                        let vi = parse_index(refs[0])?;
                        let ti = if refs.len() > 1 {
                            parse_index(refs[1])?
                        } else {
                            0
                        };
                        let ni = if refs.len() > 2 {
                            parse_index(refs[2])?
                        } else {
                            0
                        };
                        face.push((vi, ti, ni));
                    }
                    if face.len() < 3 {
                        return Err(parse_error("face needs at least 3 vertices".into()));
                    }
                    faces.push(face);
                }
                _ => {}
            }
        }
        let resolve = |index: i64, len: usize, what: &str| -> Result<usize, ObjError> {
            if index == 0 {
                return Ok(usize::MAX);
            }
            let resolved = if index > 0 {
                index - 1
            } else {
                len as i64 + index
            };
            if resolved < 0 || resolved >= len as i64 {
                return Err(ObjError::Parse {
                    line: 0,
                    message: format!("{what} index {index} out of range"),
                });
            }
            Ok(resolved as usize)
        };
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut remap: HashMap<(usize, usize, usize), u32> = HashMap::new();
        let mut computed_normals = vec![Vec3::ZERO; positions.len()];
        if !has_normals {
            for face in &faces {
                for triangle in face.windows(3) {
                    let ids: Vec<usize> = triangle
                        .iter()
                        .map(|(vi, _, _)| resolve(*vi, positions.len(), "vertex").unwrap_or(usize::MAX))
                        .collect();
                    if ids.iter().any(|id| *id == usize::MAX) {
                        continue;
                    }
                    let (a, b, c) = (positions[ids[0]], positions[ids[1]], positions[ids[2]]);
                    let n = (b - a).cross(c - a);
                    for id in ids {
                        computed_normals[id] += n;
                    }
                }
            }
        }
        for face in &faces {
            let mut face_indices = Vec::new();
            for (vi, ti, ni) in face {
                let pi = resolve(*vi, positions.len(), "vertex")?;
                let ti = resolve(*ti, uvs.len(), "uv")?;
                let ni = resolve(*ni, normals.len(), "normal")?;
                let key = (pi, ti, ni);
                let index = match remap.get(&key) {
                    Some(index) => *index,
                    None => {
                        let normal = if ni != usize::MAX {
                            normals[ni]
                        } else if !has_normals {
                            computed_normals[pi].normalize_or_zero()
                        } else {
                            Vec3::Y
                        };
                        let uv = if ti != usize::MAX {
                            uvs[ti]
                        } else {
                            [0.0, 0.0]
                        };
                        vertices.push(Vertex {
                            position: positions[pi].to_array(),
                            normal: normal.to_array(),
                            uv,
                        });
                        let index = vertices.len() as u32 - 1;
                        remap.insert(key, index);
                        index
                    }
                };
                face_indices.push(index);
            }
            for i in 1..face_indices.len() - 1 {
                indices.push(face_indices[0]);
                indices.push(face_indices[i]);
                indices.push(face_indices[i + 1]);
            }
        }
        Ok(Mesh { vertices, indices })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_has_24_vertices_and_36_indices() {
        let cube = Mesh::cube();
        assert_eq!(cube.vertices.len(), 24);
        assert_eq!(cube.indices.len(), 36);
    }

    #[test]
    fn sphere_has_reasonable_topology() {
        let sphere = Mesh::uv_sphere(1.0, 16, 8);
        assert_eq!(sphere.vertices.len(), 17 * 9);
        assert_eq!(sphere.indices.len(), 16 * 8 * 6);
        for v in &sphere.vertices {
            let length = Vec3::from_array(v.position).length();
            assert!((length - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn obj_parser_handles_quads_and_missing_normals() {
        let source = "\
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
f 1 2 3 4
";
        let mesh = Mesh::parse_obj(source).unwrap();
        assert_eq!(mesh.indices.len(), 6);
        assert_eq!(mesh.vertices.len(), 4);
        for v in &mesh.vertices {
            assert!((Vec3::from_array(v.normal).length() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn obj_parser_handles_normal_and_uv_indices() {
        let source = "\
v 0 0 0
v 1 0 0
v 0 1 0
vt 0 0
vt 1 0
vt 0 1
vn 0 0 1
f 1/1/1 2/2/1 3/3/1
";
        let mesh = Mesh::parse_obj(source).unwrap();
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.vertices[0].uv, [0.0, 0.0]);
        assert_eq!(mesh.vertices[1].normal, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn obj_parser_rejects_bad_input() {
        assert!(Mesh::parse_obj("v 0 0\n").is_err());
        assert!(Mesh::parse_obj("f 1 2\n").is_err());
    }
}
