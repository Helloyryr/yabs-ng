use super::{mix, ChaCha8Rng};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy)]
struct Vec3([f32; 3]);

impl Vec3 {
    const fn new(x: f32, y: f32, z: f32) -> Self {
        Self([x, y, z])
    }

    fn dot(self, rhs: Self) -> f32 {
        self.0[0] * rhs.0[0] + self.0[1] * rhs.0[1] + self.0[2] * rhs.0[2]
    }

    fn cross(self, rhs: Self) -> Self {
        let [a, b, c] = self.0;
        let [x, y, z] = rhs.0;
        Self::new(b * z - c * y, c * x - a * z, a * y - b * x)
    }

    fn unit(self) -> Self {
        self * self.dot(self).sqrt().recip()
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] + rhs.0[axis]))
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] - rhs.0[axis]))
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self(self.0.map(|v| v * rhs))
    }
}

#[derive(Clone, Copy)]
struct Ray {
    origin: Vec3,
    dir: Vec3,
    inverse: Vec3,
}

impl Ray {
    fn new(origin: Vec3, dir: Vec3) -> Self {
        Self {
            origin,
            dir,
            inverse: Vec3(dir.0.map(f32::recip)),
        }
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    fn union(self, other: Self) -> Self {
        Self {
            min: Vec3(std::array::from_fn(|i| self.min.0[i].min(other.min.0[i]))),
            max: Vec3(std::array::from_fn(|i| self.max.0[i].max(other.max.0[i]))),
        }
    }

    fn intersects(self, ray: Ray, mut far: f32) -> bool {
        let mut near = 0.001_f32;
        for axis in 0..3 {
            let origin = ray.origin.0[axis];
            if ray.dir.0[axis] == 0.0 {
                if origin < self.min.0[axis] || origin > self.max.0[axis] {
                    return false;
                }
                continue;
            }
            let a = (self.min.0[axis] - origin) * ray.inverse.0[axis];
            let b = (self.max.0[axis] - origin) * ray.inverse.0[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Sphere { center: Vec3, radius: f32 },
    Triangle { base: Vec3, a: Vec3, b: Vec3 },
}

impl Shape {
    fn bounds(self) -> Bounds {
        match self {
            Self::Sphere { center, radius } => {
                let offset = Vec3([radius; 3]);
                Bounds {
                    min: center - offset,
                    max: center + offset,
                }
            }
            Self::Triangle { base, a, b } => {
                let lo = Vec3(std::array::from_fn(|i| {
                    0.0_f32.min(a.0[i]).min(b.0[i]) - 0.001
                }));
                let hi = Vec3(std::array::from_fn(|i| {
                    0.0_f32.max(a.0[i]).max(b.0[i]) + 0.001
                }));
                Bounds {
                    min: base + lo,
                    max: base + hi,
                }
            }
        }
    }

    fn hit(self, ray: Ray, far: f32) -> Option<(f32, Vec3)> {
        match self {
            Self::Sphere { center, radius } => {
                let offset = ray.origin - center;
                let along = offset.dot(ray.dir);
                let discriminant = along * along - (offset.dot(offset) - radius * radius);
                if discriminant < 0.0 {
                    return None;
                }
                let root = discriminant.sqrt();
                let near = -along - root;
                let t = if near > 0.001 { near } else { -along + root };
                (t > 0.001 && t < far).then(|| (t, (offset + ray.dir * t) * radius.recip()))
            }
            Self::Triangle { base, a, b } => {
                let h = ray.dir.cross(b);
                let determinant = a.dot(h);
                if determinant.abs() < 1e-7 {
                    return None;
                }
                let inverse = determinant.recip();
                let offset = ray.origin - base;
                let u = inverse * offset.dot(h);
                let q = offset.cross(a);
                let v = inverse * ray.dir.dot(q);
                let t = inverse * b.dot(q);
                (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.001 && t < far)
                    .then(|| (t, a.cross(b).unit()))
            }
        }
    }
}

struct Object {
    shape: Shape,
    albedo: f32,
}

enum Children {
    Branch(usize, usize),
    Leaf(std::ops::Range<usize>),
}

struct Node {
    bounds: Bounds,
    children: Children,
}

pub(super) struct Scene {
    objects: Vec<Object>,
    nodes: Vec<Node>,
    camera: f32,
}

fn build(nodes: &mut Vec<Node>, objects: &mut [Object], offset: usize) -> usize {
    let bounds = objects
        .iter()
        .map(|object| object.shape.bounds())
        .reduce(Bounds::union)
        .unwrap();
    let children = if objects.len() <= 4 {
        Children::Leaf(offset..offset + objects.len())
    } else {
        let extent = (bounds.max - bounds.min).0;
        let axis = (0..3)
            .max_by(|&a, &b| extent[a].total_cmp(&extent[b]))
            .unwrap();
        objects.sort_by(|a, b| {
            let center = |object: &Object| {
                let bounds = object.shape.bounds();
                bounds.min.0[axis] + bounds.max.0[axis]
            };
            center(a).total_cmp(&center(b))
        });
        let mid = objects.len() / 2;
        let (left, right) = objects.split_at_mut(mid);
        Children::Branch(
            build(nodes, left, offset),
            build(nodes, right, offset + mid),
        )
    };
    let index = nodes.len();
    nodes.push(Node { bounds, children });
    index
}

pub(super) fn input(seed: u64) -> Scene {
    let mut rng = ChaCha8Rng::new(seed, 6);
    let mut random = || (rng.next_u64() & 1023) as f32 / 1024.0;
    let mut objects: Vec<_> = (0..256)
        .map(|i| {
            let center = Vec3::new(
                (random() - 0.5) * 16.0,
                (random() - 0.5) * 12.0,
                random() * 22.0 + 3.0,
            );
            let radius = 0.15 + random() * 0.95;
            let shape = if i % 3 == 0 {
                Shape::Triangle {
                    base: center,
                    a: Vec3::new(radius, 0.1, -0.2),
                    b: Vec3::new(0.1, radius, 1.0),
                }
            } else {
                Shape::Sphere { center, radius }
            };
            Object {
                shape,
                albedo: 0.2 + random() * 0.7,
            }
        })
        .collect();
    let mut nodes = Vec::with_capacity(127);
    build(&mut nodes, &mut objects, 0);
    Scene {
        objects,
        nodes,
        camera: random() * 0.25,
    }
}

impl Scene {
    fn trace(&self, node: usize, ray: Ray, hit: &mut (f32, Vec3, f32)) {
        let node = &self.nodes[node];
        if !node.bounds.intersects(ray, hit.0) {
            return;
        }
        match &node.children {
            Children::Branch(left, right) => {
                self.trace(*left, ray, hit);
                self.trace(*right, ray, hit);
            }
            Children::Leaf(indices) => {
                for object in &self.objects[indices.clone()] {
                    if let Some((distance, normal)) = object.shape.hit(ray, hit.0) {
                        *hit = (distance, normal, object.albedo);
                    }
                }
            }
        }
    }

    fn shade(&self, ray: Ray, bounces: u8) -> f32 {
        let mut hit = (f32::INFINITY, Vec3::new(0.0, 0.0, 0.0), 0.0);
        self.trace(self.nodes.len() - 1, ray, &mut hit);
        let (distance, mut normal, albedo) = hit;
        if !distance.is_finite() {
            return 0.28 + 0.22 * ray.dir.0[1];
        }
        if normal.dot(ray.dir) > 0.0 {
            normal = normal * -1.0;
        }
        let light = albedo * (0.15 + 0.65 * normal.dot(Vec3::new(-0.36, 0.48, -0.8)).max(0.0));
        if bounces == 0 {
            return light;
        }
        let reflected = (ray.dir - normal * (2.0 * ray.dir.dot(normal))).unit();
        let origin = ray.origin + ray.dir * distance + normal * 0.002;
        light + self.shade(Ray::new(origin, reflected), bounces - 1) * albedo * 0.3
    }

    pub fn run(&self, unit: usize) -> u64 {
        let tile = unit % 64;
        let mut sum = 0;
        for y in (tile / 8 * 16)..(tile / 8 * 16 + 16) {
            for x in (tile % 8 * 16)..(tile % 8 * 16 + 16) {
                let camera = Vec3::new(self.camera, 0.0, 0.0);
                let dir = Vec3::new(
                    (x as f32 + 0.5) / 96.0 - 2.0 / 3.0,
                    (y as f32 + 0.5) / 128.0 - 0.5,
                    1.0,
                )
                .unit();
                sum = mix(sum, self.shade(Ray::new(camera, dir), 2).to_bits().into());
            }
        }
        sum
    }
}
