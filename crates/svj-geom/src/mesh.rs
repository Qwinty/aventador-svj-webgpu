//! Indexed triangle buffer. Front faces wind counter-clockwise seen from outside.
use glam::{Mat4, Vec2, Vec3};
use svj_core::{vertex::oct_encode, MaterialId, PartId, SurfaceVertex};

#[derive(Clone, Default)]
pub struct MeshBuffer {
    pub vertices: Vec<SurfaceVertex>,
    pub indices: Vec<u32>,
}

impl MeshBuffer {
    pub fn vertex(&mut self, p: Vec3, n: Vec3, t: Vec3, uv: Vec2, m: MaterialId, part: PartId) -> u32 {
        self.vertices.push(SurfaceVertex::new(p, n, t, uv, m, part));
        self.vertices.len() as u32 - 1
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Tessellate `f(u, v) -> (position, uv in metres)` over [0,1]². Normals and tangents come
    /// from central differences; the outward side is ∂u × ∂v.
    pub fn surface(
        &mut self,
        nu: usize,
        nv: usize,
        m: MaterialId,
        part: PartId,
        f: impl Fn(f32, f32) -> (Vec3, Vec2),
    ) {
        let base = self.vertices.len() as u32;
        let h = 1e-3;
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let (p, uv) = f(u, v);
                let du = f((u + h).min(1.0), v).0 - f((u - h).max(0.0), v).0;
                let dv = f(u, (v + h).min(1.0)).0 - f(u, (v - h).max(0.0)).0;
                let n = du.cross(dv).normalize_or(Vec3::Y);
                self.vertex(p, n, du.normalize_or(Vec3::X), uv, m, part);
            }
        }
        let w = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = base + j * w + i;
                self.quad(a, a + 1, a + w + 1, a + w);
            }
        }
    }

    /// Append `other` moved by `xf`. Mirroring transforms flip winding automatically.
    pub fn append(&mut self, other: &MeshBuffer, xf: Mat4) {
        let base = self.vertices.len() as u32;
        let normal_xf = xf.inverse().transpose();
        self.vertices.extend(other.vertices.iter().map(|v| SurfaceVertex {
            position: xf.transform_point3(v.pos()).to_array(),
            normal: oct_encode(normal_xf.transform_vector3(v.n())),
            tangent: oct_encode(xf.transform_vector3(v.t())),
            ..*v
        }));
        let flip = xf.determinant() < 0.0;
        self.indices.extend(other.indices.chunks_exact(3).flat_map(|t| {
            let (a, b, c) = (t[0] + base, t[1] + base, t[2] + base);
            if flip { [a, c, b] } else { [a, b, c] }
        }));
    }

    /// Reassign every vertex to `part`.
    pub fn set_part(&mut self, part: PartId) {
        for v in &mut self.vertices {
            v.material_part = (v.material_part & 0xffff) | ((part.0 as u32) << 16);
        }
    }

    pub fn aabb(&self) -> (Vec3, Vec3) {
        self.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.pos()), hi.max(v.pos())))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.indices.len() % 3 != 0 {
            return Err("index count is not a multiple of 3".into());
        }
        let n = self.vertices.len() as u32;
        if let Some(i) = self.indices.iter().find(|&&i| i >= n) {
            return Err(format!("index {i} out of range ({n} vertices)"));
        }
        for (i, v) in self.vertices.iter().enumerate() {
            if !v.pos().is_finite() || !v.uv[0].is_finite() || !v.uv[1].is_finite() {
                return Err(format!("vertex {i} is not finite"));
            }
            if v.material() as usize >= svj_core::materials::MATERIAL_COUNT
                || v.part().0 as usize >= svj_core::PART_COUNT
            {
                return Err(format!("vertex {i} has a bad material or part id"));
            }
        }
        for t in self.indices.chunks_exact(3) {
            let p = |k: usize| self.vertices[t[k] as usize].part();
            if p(0) != p(1) || p(0) != p(2) {
                return Err(format!("triangle {t:?} spans two parts"));
            }
        }
        Ok(())
    }
}
