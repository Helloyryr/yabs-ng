use super::{mix, ChaCha8Rng};
use std::{cmp::Reverse, collections::BinaryHeap};

const VERTICES: usize = 1 << 16;
const DEGREE: usize = 16;
const VISITS: usize = 512;

#[derive(Clone, Copy)]
struct Edge {
    to: u32,
    weight: u32,
}

pub(super) struct Graph {
    offsets: Vec<u32>,
    edges: Vec<Edge>,
    step: usize,
}

pub(super) fn input(seed: u64) -> Graph {
    let mut rng = ChaCha8Rng::new(seed, 3);
    let mut offsets = Vec::with_capacity(VERTICES + 1);
    let mut edges = Vec::with_capacity(VERTICES * DEGREE);
    // Shuffle vertex IDs so nearby road segments do not share cache lines.
    let mut ids: Vec<u32> = (0..VERTICES as u32).collect();
    for i in (1..VERTICES).rev() {
        ids.swap(i, (rng.next_u64() % (i + 1) as u64) as usize);
    }
    let mut inverse = vec![0; VERTICES];
    for (position, &id) in ids.iter().enumerate() {
        inverse[id as usize] = position;
    }
    for position in inverse {
        offsets.push(edges.len() as u32);
        for edge in 0..DEGREE {
            let random = rng.next_u64() as usize;
            let (x, y): (isize, isize) = if edge < 4 {
                [(1, 0), (0, 1), (-1, 0), (0, -1)][edge]
            } else {
                (
                    (random & 15) as isize - 7,
                    ((random >> 4) & 15) as isize - 7,
                )
            };
            let to = ((position as isize / 256 + y).rem_euclid(256) * 256
                + (position as isize % 256 + x).rem_euclid(256)) as usize;
            edges.push(Edge {
                to: ids[to],
                weight: (x.abs() + y.abs() + 1) as u32 * 4 + ((random >> 12) & 31) as u32,
            });
        }
    }
    offsets.push(edges.len() as u32);
    Graph {
        edges,
        offsets,
        step: (rng.next_u64() as usize & (VERTICES - 1)) | 1,
    }
}

pub(super) struct Scratch {
    frontier: BinaryHeap<Reverse<(u32, u32)>>,
    distances: Vec<u32>,
    visited: Vec<u32>,
}

impl Scratch {
    pub fn new() -> Self {
        Self {
            frontier: BinaryHeap::with_capacity(VISITS * DEGREE + 1),
            distances: vec![u32::MAX; VERTICES],
            visited: Vec::with_capacity(VISITS * DEGREE + 1),
        }
    }

    pub fn run(&mut self, graph: &Graph, unit: usize) -> u64 {
        let start = (unit.wrapping_mul(graph.step) & (VERTICES - 1)) as u32;
        self.frontier.clear();
        self.frontier.push(Reverse((0, start)));
        self.distances[start as usize] = 0;
        self.visited.push(start);
        let mut settled = 0;
        let mut digest = u64::from(start);
        // Find the exact distances of the nearest 512 vertices, including the source.
        while let Some(Reverse((distance, vertex))) = self.frontier.pop() {
            if distance != self.distances[vertex as usize] {
                continue;
            }
            digest = mix(digest, (u64::from(vertex) << 32) | u64::from(distance));
            settled += 1;
            if settled == VISITS {
                break;
            }
            let from = graph.offsets[vertex as usize] as usize;
            let to = graph.offsets[vertex as usize + 1] as usize;
            for edge in &graph.edges[from..to] {
                let next = distance + edge.weight;
                let known = &mut self.distances[edge.to as usize];
                if next < *known {
                    if *known == u32::MAX {
                        self.visited.push(edge.to);
                    }
                    *known = next;
                    self.frontier.push(Reverse((next, edge.to)));
                }
            }
        }
        for vertex in self.visited.drain(..) {
            let distance = std::mem::replace(&mut self.distances[vertex as usize], u32::MAX);
            digest = mix(digest, (u64::from(vertex) << 32) | u64::from(distance));
        }
        digest
    }
}
