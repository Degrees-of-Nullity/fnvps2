/// How far it is to the first wall, tried one by one.
pub fn first_wall(walls: &[[[f32; 3]; 3]], from: [f32; 3], dir: [f32; 3]) -> f32 {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    walls.iter().filter_map(|t| {
        let (u, v, to) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(from, t[0]));
        let x = cross(dir, v);
        let d = dot(u, x);
        if d.abs() < 1e-6 {
            return None;
        }
        let (s, y) = (dot(to, x) / d, cross(to, u));
        let (w, at) = (dot(dir, y) / d, dot(v, y) / d);
        // A little inside, so that a shot along an edge is no question.
        (s > 0.002 && w > 0.002 && s + w < 0.998 && at > 0.0).then_some(at)
    }).fold(f32::INFINITY, f32::min)
}
