use super::{checksum, ChaCha8Rng};

const BLOCK: usize = 32 * 1024;
const BLOCKS: usize = 96;
const HASH_SIZE: usize = 1 << 13;

pub(super) fn input(seed: u64) -> Vec<u8> {
    let mut rng = ChaCha8Rng::new(seed, 1);
    let mut data = vec![0; BLOCK * BLOCKS];
    for block in data.as_chunks_mut::<BLOCK>().0 {
        let mut dictionary = [0; 768];
        rng.fill_bytes(&mut dictionary);
        for (i, row) in block.as_chunks_mut::<128>().0.iter_mut().enumerate() {
            let selector = rng.next_u64();
            match selector % 5 {
                0 => rng.fill_bytes(row),
                1 | 2 => {
                    let at = (selector as usize % 672) & !31;
                    row[..96].copy_from_slice(&dictionary[at..at + 96]);
                    rng.fill_bytes(&mut row[96..]);
                }
                _ => {
                    const JSON: &[u8] = br#"{"event":"page_view","method":"GET","status":200,"route":"/api/items","cached":true,"tags":["api","public"]}"#;
                    row[..JSON.len()].copy_from_slice(JSON);
                    row[JSON.len()..JSON.len() + 8].copy_from_slice(&selector.to_le_bytes());
                    row[125..].copy_from_slice(&(i as u32).to_le_bytes()[..3]);
                }
            }
        }
    }
    data
}

pub(super) struct Scratch {
    positions: Vec<u16>,
    encoded: Vec<u8>,
    decoded: Vec<u8>,
}

impl Scratch {
    pub fn new() -> Self {
        Self {
            positions: vec![u16::MAX; HASH_SIZE],
            encoded: Vec::with_capacity(2 * BLOCK + 4),
            decoded: Vec::with_capacity(BLOCK),
        }
    }

    fn emit(&mut self, literals: &[u8], distance: usize, length: usize) {
        self.encoded
            .extend_from_slice(&(literals.len() as u16).to_le_bytes());
        self.encoded
            .extend_from_slice(&(length as u16).to_le_bytes());
        self.encoded.extend_from_slice(literals);
        if length != 0 {
            self.encoded
                .extend_from_slice(&(distance as u16).to_le_bytes());
        }
    }

    fn round_trip(&mut self, block: &[u8]) -> &[u8] {
        self.positions.fill(u16::MAX);
        self.encoded.clear();
        let (mut cursor, mut anchor) = (0, 0);
        while cursor + 4 <= block.len() {
            let word = u32::from_le_bytes(block[cursor..cursor + 4].try_into().unwrap());
            let hash = (word.wrapping_mul(0x9e37_79b1) >> 19) as usize;
            let previous = usize::from(std::mem::replace(&mut self.positions[hash], cursor as u16));
            if previous >= cursor || block[previous..previous + 4] != block[cursor..cursor + 4] {
                cursor += 1;
                continue;
            }
            let mut length = 4;
            while cursor + length < block.len()
                && block[previous + length] == block[cursor + length]
            {
                length += 1;
            }
            self.emit(&block[anchor..cursor], cursor - previous, length);
            cursor += length;
            anchor = cursor;
        }
        self.emit(&block[anchor..], 0, 0);

        self.decoded.clear();
        let mut stream = self.encoded.as_slice();
        loop {
            let literals = u16::from_le_bytes([stream[0], stream[1]]) as usize;
            let length = u16::from_le_bytes([stream[2], stream[3]]) as usize;
            self.decoded.extend_from_slice(&stream[4..4 + literals]);
            stream = &stream[4 + literals..];
            if length == 0 {
                break;
            }
            let distance = u16::from_le_bytes([stream[0], stream[1]]) as usize;
            let source = self.decoded.len() - distance;
            for index in source..source + length {
                self.decoded.push(self.decoded[index]);
            }
            stream = &stream[2..];
        }
        assert_eq!(self.decoded.as_slice(), block, "LZ round trip failed");
        &self.decoded
    }

    pub fn run(&mut self, input: &[u8], unit: usize) -> u64 {
        let start = unit % BLOCKS * BLOCK;
        let decoded = checksum(self.round_trip(&input[start..start + BLOCK]));
        decoded.rotate_left(13) ^ checksum(&self.encoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compressed_blocks_round_trip_byte_for_byte() {
        let data = input(19);
        let mut scratch = Scratch::new();
        for block in data.as_chunks::<BLOCK>().0 {
            assert_eq!(scratch.round_trip(block), block);
            assert!(scratch.encoded.len() < block.len());
        }
        for block in [vec![0; BLOCK], (0..BLOCK).map(|i| i as u8).collect()] {
            assert_eq!(scratch.round_trip(&block), &block);
        }
    }
}
