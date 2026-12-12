use super::{mix, ChaCha8Rng};

const ROWS: usize = 1 << 16;
const BATCH: usize = 2048;
const KEYS: usize = 1 << 12;
const GROUPS: usize = 64;

#[derive(Clone, Copy)]
struct Row {
    customer: u32,
    time: u32,
    amount: u32,
    flags: u32,
}

#[derive(Clone, Copy)]
struct Customer {
    id: u32,
    region: u32,
    tier: u32,
}

pub(super) struct Data {
    rows: Vec<Row>,
    customers: Vec<Customer>,
}

fn slot(key: u32) -> usize {
    (key.wrapping_mul(0x9e37_79b1) >> 19) as usize
}

impl Data {
    fn lookup(&self, key: u32) -> Customer {
        let mut index = slot(key);
        while self.customers[index].id != key {
            index = (index + 1) & (self.customers.len() - 1);
        }
        self.customers[index]
    }
}

pub(super) fn input(seed: u64) -> Data {
    let mut rng = ChaCha8Rng::new(seed, 4);
    let mut customers = vec![
        Customer {
            id: 0,
            region: 0,
            tier: 0
        };
        KEYS * 2
    ];
    let keys: Vec<_> = (0..KEYS)
        .map(|id| {
            let key = (id as u32 + 1).wrapping_mul(0xa81d_9c6b);
            let random = rng.next_u64() as u32;
            let mut at = slot(key);
            while customers[at].id != 0 {
                at = (at + 1) & (customers.len() - 1);
            }
            customers[at] = Customer {
                id: key,
                region: random & 15,
                tier: (random >> 4) & 3,
            };
            key
        })
        .collect();
    let rows = (0..ROWS)
        .map(|_| {
            let value = rng.next_u64();
            Row {
                customer: keys[value as usize & (KEYS - 1)],
                time: (value >> 32) as u32 % 365,
                amount: (value >> 12) as u32 % 100_000,
                flags: (value >> 48) as u32,
            }
        })
        .collect();
    Data { rows, customers }
}

pub(super) struct Scratch(Vec<Row>);

impl Scratch {
    pub fn new() -> Self {
        Self(Vec::with_capacity(BATCH))
    }

    pub fn run(&mut self, data: &Data, unit: usize) -> u64 {
        let offset = unit % (ROWS / BATCH) * BATCH;
        self.0.clear();
        self.0.extend_from_slice(&data.rows[offset..offset + BATCH]);
        self.0
            .sort_unstable_by_key(|row| (row.time, row.customer, row.amount, row.flags));
        let mut groups = [0u64; GROUPS];
        let mut checksum = 0;
        for row in &self.0 {
            let customer = data.lookup(row.customer);
            let group = (customer.region * 4 + customer.tier) as usize;
            let value = ((row.time as u64) << 48) | ((row.flags as u64) << 32) | row.amount as u64;
            checksum = mix(
                checksum,
                value ^ (u64::from(row.customer) << 16) ^ group as u64,
            );
            if row.flags & 3 != 0 && row.time >= 30 && row.amount >= 200 * (customer.tier + 1) {
                groups[group] += u64::from(row.amount) + (1 << 32);
            }
        }
        groups.into_iter().fold(checksum, mix)
    }
}
