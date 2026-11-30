//! Vectors in space, over `[f32; 3]` (the 3D view's) or `[f64; 3]`
//! (x east, y north, z up, or whatever frame the caller keeps): the
//! formulas every 3D mesh needs, once.

use std::ops::{Add, Mul, Sub};

pub fn sub<T: Copy + Sub<Output = T>>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn dot<T: Copy + Add<Output = T> + Mul<Output = T>>(a: [T; 3], b: [T; 3]) -> T {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross<T: Copy + Sub<Output = T> + Mul<Output = T>>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// A triangle's normal, the side its corners turn counter-clockwise
/// seen from; as long as twice its area (zero for none).
pub fn normal<T: Copy + Sub<Output = T> + Mul<Output = T>>(t: &[[T; 3]; 3]) -> [T; 3] {
    cross(sub(t[1], t[0]), sub(t[2], t[0]))
}

/// `a` made 1 long; None when it has no length.
pub fn unit(a: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot(a, a).sqrt();
    (l > 1e-12).then(|| a.map(|v| v / l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_faces_where_it_turns_counter_clockwise() {
        let t = [[0.0f32, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]];
        assert_eq!(normal(&t), [0.0, 0.0, 4.0], "up, twice the area long");
        assert_eq!(normal(&[t[0], t[2], t[1]]), [0.0, 0.0, -4.0]);
        assert_eq!(unit(normal(&t)), Some([0.0, 0.0, 1.0]));
        assert_eq!(unit(normal(&[t[0], t[0], t[1]])), None);
        assert_eq!(normal(&[[0.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]), [1.0, 0.0, 0.0]);
    }
}
