//! Bends the finished car on purpose, by a known amount. Whatever claims to measure shape has to find it again:
//! `svj-lint`'s class A rules and `tools/shape/outline.py` are calibrated with it.
use glam::Vec3;
use svj_core::vertex::oct_encode;
use svj_geom::MeshBuffer;

/// How far a point beside the middle of a bend goes along with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// One soft hill: 1 in the middle, 0 at `reach`, no edge anywhere.
    Bump,
    /// Waves of length `reach` along `along`, dying out over two lengths.
    Wave,
    /// Flat up to the middle, then curved: the tilt runs on, the curvature jumps. Dies out beyond `reach`.
    Knee,
}

#[derive(Clone, Copy, Debug)]
pub struct Bend {
    pub form: Form,
    pub at: Vec3,
    /// Direction and height, metres.
    pub push: Vec3,
    /// Along the surface, for `Wave` and `Knee`.
    pub along: Vec3,
    pub reach: f32,
}

impl Bend {
    /// `FORM:x,y,z:px,py,pz:ax,ay,az:reach`, metres. `along` is always written, a bump ignores it.
    pub fn parse(s: &str) -> Result<Bend, String> {
        let w: Vec<&str> = s.split(':').collect();
        let [form, at, push, along, reach] = w[..] else { return Err(format!("{s}: FORM:AT:PUSH:ALONG:REACH")) };
        let vec = |t: &str| -> Result<Vec3, String> {
            let v: Vec<f32> = t.split(',').map(|x| x.parse().map_err(|_| format!("{t}: three numbers"))).collect::<Result<_, _>>()?;
            if v.len() == 3 { Ok(Vec3::from_slice(&v)) } else { Err(format!("{t}: three numbers")) }
        };
        let form = match form {
            "bump" => Form::Bump,
            "wave" => Form::Wave,
            "knee" => Form::Knee,
            f => return Err(format!("no form {f}")),
        };
        Ok(Bend { form, at: vec(at)?, push: vec(push)?, along: vec(along)?.normalize_or_zero(), reach: reach.parse().map_err(|_| format!("{reach}: a number"))? })
    }

    /// Share of `push` at `p`, and its slope.
    fn share(&self, p: Vec3) -> (f32, Vec3) {
        let d = p - self.at;
        // 1 in the middle, 0 with no slope and no bend at `far`.
        let hill = |far: f32| {
            let u = 1.0 - d.length_squared() / (far * far);
            if u <= 0.0 { (0.0, Vec3::ZERO) } else { (u * u * u, d * (-6.0 * u * u / (far * far))) }
        };
        let x = d.dot(self.along);
        let times = |(h, dh): (f32, Vec3), f: f32, df: f32| (h * f, dh * f + self.along * (h * df));
        match self.form {
            Form::Bump => hill(self.reach),
            Form::Wave => {
                let k = std::f32::consts::TAU / self.reach;
                times(hill(2.0 * self.reach), (k * x).cos(), -k * (k * x).sin())
            }
            Form::Knee => {
                let u = x.max(0.0) / self.reach;
                times(hill(2.0 * self.reach), u * u, 2.0 * u / self.reach)
            }
        }
    }

    /// Moves the points and turns their normals with the surface.
    pub fn apply(&self, m: &mut MeshBuffer) {
        for v in &mut m.vertices {
            let (h, slope) = self.share(v.pos());
            if h == 0.0 && slope == Vec3::ZERO {
                continue;
            }
            // Inverse transpose of 1 + push * slope^T.
            let n = v.n();
            let n = n - slope * (self.push.dot(n) / (1.0 + slope.dot(self.push)));
            v.position = (v.pos() + self.push * h).to_array();
            v.normal = oct_encode(n.normalize());
        }
    }
}
