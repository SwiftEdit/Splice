//! Small 3D helpers for the tunnel's tumbling meshes.

pub type V3 = [f32; 3];

pub struct Mesh {
    pub v: Vec<V3>,
    pub f: Vec<Vec<usize>>,
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn norm(v: V3) -> V3 {
    let l = dot(v, v).sqrt();
    let l = if l == 0.0 { 1.0 } else { l };
    [v[0] / l, v[1] / l, v[2] / l]
}

pub fn centroid(vs: &[V3], face: &[usize]) -> V3 {
    let mut r = [0.0; 3];
    for &k in face {
        r = [r[0] + vs[k][0], r[1] + vs[k][1], r[2] + vs[k][2]];
    }
    let n = face.len() as f32;
    [r[0] / n, r[1] / n, r[2] / n]
}

/// Rotates `p` by the angles `a` around x, then y, then z.
pub fn rot(p: V3, a: V3) -> V3 {
    let [x, y, z] = p;
    let (sn, cs) = a[0].sin_cos();
    let (y1, z1) = (y * cs - z * sn, y * sn + z * cs);
    let (sn, cs) = a[1].sin_cos();
    let (x2, z2) = (x * cs + z1 * sn, -x * sn + z1 * cs);
    let (sn, cs) = a[2].sin_cos();
    [x2 * cs - y1 * sn, x2 * sn + y1 * cs, z2]
}

impl Mesh {
    /// Orients every face outwards (normal pointing away from the origin).
    fn new(v: Vec<V3>, faces: &[&[usize]]) -> Self {
        let f = faces
            .iter()
            .map(|fc| {
                let n = cross(sub(v[fc[1]], v[fc[0]]), sub(v[fc[2]], v[fc[0]]));
                let mut fc = fc.to_vec();
                if dot(n, centroid(&v, &fc)) < 0.0 {
                    fc.reverse();
                }
                fc
            })
            .collect();
        Self { v, f }
    }

    pub fn octahedron() -> Self {
        let v = vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
        Self::new(v, &[&[0, 2, 4], &[2, 1, 4], &[1, 3, 4], &[3, 0, 4], &[2, 0, 5], &[1, 2, 5], &[3, 1, 5], &[0, 3, 5]])
    }

    pub fn cube() -> Self {
        let v = vec![[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]];
        Self::new(v, &[&[0, 1, 2, 3], &[4, 5, 6, 7], &[0, 1, 5, 4], &[2, 3, 7, 6], &[1, 2, 6, 5], &[0, 3, 7, 4]])
    }
}
