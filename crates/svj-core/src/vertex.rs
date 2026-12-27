use crate::{MaterialId, PartId};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

/// 32-byte GPU vertex. WGSL layout: position float32x3 @0, normal snorm16x2 @12,
/// tangent snorm16x2 @16, uv float32x2 @20, material_part uint32 @28.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SurfaceVertex {
    pub position: [f32; 3],
    /// Octahedral snorm16x2, outward.
    pub normal: u32,
    /// Octahedral snorm16x2: direction of increasing u (carbon warp, brushing direction).
    pub tangent: u32,
    /// Surface coordinates in METRES so procedural textures have real-world scale.
    pub uv: [f32; 2],
    /// Low 16 bits MaterialId, high 16 bits PartId.
    pub material_part: u32,
}

impl SurfaceVertex {
    pub fn new(p: Vec3, n: Vec3, t: Vec3, uv: Vec2, m: MaterialId, part: PartId) -> Self {
        Self {
            position: p.to_array(),
            normal: oct_encode(n),
            tangent: oct_encode(t),
            uv: uv.to_array(),
            material_part: (m as u32) | ((part.0 as u32) << 16),
        }
    }
    pub fn pos(&self) -> Vec3 {
        Vec3::from_array(self.position)
    }
    pub fn n(&self) -> Vec3 {
        oct_decode(self.normal)
    }
    pub fn t(&self) -> Vec3 {
        oct_decode(self.tangent)
    }
    pub fn material(&self) -> u32 {
        self.material_part & 0xffff
    }
    pub fn part(&self) -> PartId {
        PartId((self.material_part >> 16) as u16)
    }
}

fn sign(a: f32) -> f32 {
    if a >= 0.0 { 1.0 } else { -1.0 }
}

/// Degenerate or NaN input encodes as +Y.
pub fn oct_encode(v: Vec3) -> u32 {
    let l1 = v.x.abs() + v.y.abs() + v.z.abs();
    let v = if l1 > 1e-20 { v / l1 } else { Vec3::Y };
    let (mut x, mut y) = (v.x, v.y);
    if v.z < 0.0 {
        (x, y) = ((1.0 - v.y.abs()) * sign(v.x), (1.0 - v.x.abs()) * sign(v.y));
    }
    let q = |a: f32| (a.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32;
    q(x) | (q(y) << 16)
}

pub fn oct_decode(e: u32) -> Vec3 {
    let d = |b: u32| ((b as u16 as i16) as f32 / 32767.0).max(-1.0);
    let (x, y) = (d(e), d(e >> 16));
    let mut v = Vec3::new(x, y, 1.0 - x.abs() - y.abs());
    let t = (-v.z).max(0.0);
    v.x -= t * sign(v.x);
    v.y -= t * sign(v.y);
    v.normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octahedral_roundtrip() {
        for i in 0..4000 {
            let a = i as f32 * 2.399963;
            let z = 1.0 - 2.0 * (i as f32 + 0.5) / 4000.0;
            let r = (1.0 - z * z).sqrt();
            let v = Vec3::new(r * a.cos(), r * a.sin(), z);
            assert!(oct_decode(oct_encode(v)).dot(v) > 0.999_999);
        }
    }
}
