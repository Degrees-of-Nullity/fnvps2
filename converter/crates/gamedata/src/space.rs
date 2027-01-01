//! Where something is: a turn stored row by row, a place and one scale.

use fnv_nif::scene;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub translation: [f32; 3],
    pub rotation: [f32; 9],
    pub scale: f32,
}

impl Default for Transform {
    fn default() -> Transform {
        Transform::IDENTITY
    }
}

pub fn turn(r: &[f32; 9], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| r[i * 3] * v[0] + r[i * 3 + 1] * v[1] + r[i * 3 + 2] * v[2])
}

/// From w x y z.
pub fn from_quat([w, x, y, z]: [f32; 4]) -> [f32; 9] {
    [
        1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y),
        2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x),
        2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y),
    ]
}

/// To x y z w, of length 1.
pub fn to_quat(m: &[f32; 9]) -> [f32; 4] {
    // The largest of the four parts is found first, so that nothing is divided by a small one.
    let [a, b, c] = [m[0], m[4], m[8]];
    let squares = [1.0 + a - b - c, 1.0 - a + b - c, 1.0 - a - b + c, 1.0 + a + b + c];
    let most = (0..4).max_by(|&i, &j| squares[i].total_cmp(&squares[j])).unwrap_or(3);
    let q = match most {
        0 => [squares[0], m[3] + m[1], m[2] + m[6], m[7] - m[5]],
        1 => [m[3] + m[1], squares[1], m[7] + m[5], m[2] - m[6]],
        2 => [m[2] + m[6], m[7] + m[5], squares[2], m[3] - m[1]],
        _ => [m[7] - m[5], m[2] - m[6], m[3] - m[1], squares[3]],
    };
    let length = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    q.map(|v| v / length)
}

impl Transform {
    pub const IDENTITY: Transform = Transform { translation: [0.0; 3], rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], scale: 1.0 };

    /// Scales, then turns, then moves.
    pub fn place(&self, p: [f32; 3]) -> [f32; 3] {
        let r = turn(&self.rotation, p);
        std::array::from_fn(|i| r[i] * self.scale + self.translation[i])
    }

    /// First `first`, then this one.
    pub fn after(&self, first: &Transform) -> Transform {
        let rotation = std::array::from_fn(|i| (0..3).map(|k| self.rotation[i / 3 * 3 + k] * first.rotation[k * 3 + i % 3]).sum());
        Transform { translation: self.place(first.translation), rotation, scale: self.scale * first.scale }
    }

    pub fn inverse(&self) -> Transform {
        let rotation = std::array::from_fn(|i| self.rotation[i % 3 * 3 + i / 3]);
        let scale = 1.0 / self.scale;
        Transform { translation: turn(&rotation, self.translation).map(|v| -v * scale), rotation, scale }
    }

    pub fn is_finite(&self) -> bool {
        self.translation.iter().chain(&self.rotation).chain([&self.scale]).all(|v| v.is_finite()) && self.scale.abs() > 1e-6
    }

    pub(crate) fn from_file(t: scene::Transform) -> Transform {
        Transform { translation: t.translation, rotation: t.rotation, scale: t.scale }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUARTER: [f32; 9] = [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    #[test]
    fn a_transform_scales_then_turns_then_moves() {
        let t = Transform { translation: [10.0, 0.0, 0.0], rotation: QUARTER, scale: 2.0 };
        assert_eq!(t.place([1.0, 0.0, 0.0]), [10.0, 2.0, 0.0]);
    }

    #[test]
    fn the_inverse_undoes_and_the_second_comes_after_the_first() {
        let t = Transform { translation: [10.0, -3.0, 5.0], rotation: QUARTER, scale: 2.0 };
        assert_eq!(t.inverse().place(t.place([1.0, 2.0, 3.0])), [1.0, 2.0, 3.0]);
        let up = Transform { translation: [0.0, 0.0, 1.0], ..Transform::IDENTITY };
        assert_eq!(t.after(&up).place([1.0, 0.0, 0.0]), t.place(up.place([1.0, 0.0, 0.0])));
        assert_ne!(up.after(&t).place([1.0, 0.0, 0.0]), t.after(&up).place([1.0, 0.0, 0.0]));
    }
}
