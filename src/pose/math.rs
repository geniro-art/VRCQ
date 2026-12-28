//! Avatar space follows Unity. +X is the wearer's right, +Y up and +Z forward.
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct V(pub f32, pub f32, pub f32);

impl V {
    pub const X: Self = Self(1., 0., 0.);
    pub const Y: Self = Self(0., 1., 0.);
    pub const Z: Self = Self(0., 0., 1.);
    pub const ZERO: Self = Self(0., 0., 0.);

    pub fn dot(self, b: Self) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }

    pub fn cross(self, b: Self) -> Self {
        Self(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        self * self.length().max(1e-7).recip()
    }

    pub fn reject(self, normal: Self) -> Self {
        self - normal * self.dot(normal)
    }

    pub fn array(self) -> [f32; 3] {
        [self.0, self.1, self.2]
    }
}

impl Add for V {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}

impl Sub for V {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}

impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, f: f32) -> Self {
        Self(self.0 * f, self.1 * f, self.2 * f)
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Q(pub f32, pub f32, pub f32, pub f32);

impl Q {
    pub const ID: Self = Self(0., 0., 0., 1.);

    pub fn axis(axis: V, degrees: f32) -> Self {
        let (s, c) = (degrees.to_radians() * 0.5).sin_cos();
        Self(s * axis.0, s * axis.1, s * axis.2, c)
    }

    pub fn inverse(self) -> Self {
        Self(-self.0, -self.1, -self.2, self.3)
    }

    pub fn vector(self) -> V {
        V(self.0, self.1, self.2)
    }

    /// Return the signed twist about a unit axis on the shortest arc.
    pub fn twist(self, axis: V) -> f32 {
        let a = self.vector().dot(axis);
        if a.abs() + self.3.abs() < 1e-6 {
            return 0.;
        }
        let turn = 2. * a.atan2(self.3).to_degrees();
        (turn + 180.).rem_euclid(360.) - 180.
    }

    // Unity's Quaternion.Euler applies the Z rotation first, then X and Y.
    pub fn angles(V(x, y, z): V) -> Self {
        Self::axis(V::Y, y) * Self::axis(V::X, x) * Self::axis(V::Z, z)
    }

    pub fn euler(self) -> V {
        let x = self * V::X;
        let y = self * V::Y;
        let z = self * V::Z;
        let (pitch, yaw, roll) = if z.0.hypot(z.2) > 1e-5 {
            ((-z.1).atan2(z.0.hypot(z.2)), z.0.atan2(z.2), x.1.atan2(y.1))
        } else {
            (
                (-z.1).signum() * std::f32::consts::FRAC_PI_2,
                (-x.2).atan2(x.0),
                0.,
            )
        };
        V(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
    }
}

impl Mul for Q {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let a = V(self.0, self.1, self.2);
        let v = V(b.0, b.1, b.2);
        let xyz = a * b.3 + v * self.3 + a.cross(v);
        Self(xyz.0, xyz.1, xyz.2, self.3 * b.3 - a.dot(v))
    }
}

impl Mul<V> for Q {
    type Output = V;
    fn mul(self, v: V) -> V {
        let a = V(self.0, self.1, self.2);
        let t = a.cross(v) * 2.;
        v + t * self.3 + a.cross(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_zxy_roundtrip_including_vertical() {
        for pitch in [-113., -90., -5., 0., 39., 90., 134.] {
            for yaw in [-175., 0., 69.] {
                let q = Q::angles(V(pitch, yaw, -29.));
                for axis in [V::X, V::Y, V::Z] {
                    assert!((Q::angles(q.euler()) * axis - q * axis).length() < 1e-5);
                    assert!((q.inverse() * (q * axis) - axis).length() < 1e-5);
                }
            }
        }
    }
}
