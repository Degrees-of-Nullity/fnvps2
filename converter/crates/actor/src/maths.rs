//! Turns, and places in space.

pub use gamedata::{from_quat, to_quat};

pub type V3 = [f32; 3];

pub fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(v: V3) -> f32 {
    v.iter().map(|v| v * v).sum::<f32>().sqrt()
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamedata::{turn, Transform};

    fn quat(i: i32) -> [f32; 4] {
        let v: [f32; 4] = std::array::from_fn(|k| ((i * 7 + k as i32 * 13) as f32).sin());
        let l = v.iter().map(|v| v * v).sum::<f32>().sqrt();
        v.map(|v| v / l)
    }

    #[test]
    fn quaternions_and_matrices_agree() {
        for i in 0..200 {
            let q = quat(i);
            let [x, y, z, w] = to_quat(&from_quat(q));
            let same: f32 = [w, x, y, z].iter().zip(&q).map(|(a, b)| a * b).sum();
            assert!((same.abs() - 1.0).abs() < 1e-5, "{q:?}");
        }
        // A quarter about z takes x to y.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let v = turn(&from_quat([s, 0.0, 0.0, s]), [1.0, 0.0, 0.0]);
        assert!((v[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn an_inverse_undoes() {
        for i in 0..50 {
            let t = Transform { translation: [i as f32, -3.0, 7.5], rotation: from_quat(quat(i)), scale: 0.5 + i as f32 * 0.1 };
            let p = [1.0, 2.0, 3.0];
            assert!(length(sub(t.inverse().place(t.place(p)), p)) < 1e-3);
            assert!(length(sub(t.after(&t).place(p), t.place(t.place(p)))) < 1e-1);
        }
    }
}
