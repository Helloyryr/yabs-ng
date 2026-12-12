use super::{mix, ChaCha8Rng};
use std::io::Write;

const DOCUMENTS: usize = 256;
const RECORDS: usize = 48;

pub(super) struct Source {
    text: Vec<u8>,
    offsets: Vec<usize>,
}

pub(super) fn input(seed: u64) -> Source {
    let mut rng = ChaCha8Rng::new(seed, 2);
    let mut text = Vec::with_capacity(1_200_000);
    let mut offsets = Vec::with_capacity(DOCUMENTS + 1);
    for _ in 0..DOCUMENTS {
        offsets.push(text.len());
        text.extend_from_slice(b"{");
        for _ in 0..RECORDS {
            let [a, b, c, d, e, f, g, h] = rng.next_u64().to_le_bytes().map(u64::from);
            write!(text, "\"route\":[{a}+{b}*{c}, {d}<{e} ? {{\"hit\":{f}+{g}}} : [{h}, {a}<{c} ? {b} : {d}]],").unwrap();
        }
        text.extend_from_slice(b"}");
    }
    offsets.push(text.len());
    Source { text, offsets }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Number(u64),
    Key(u64),
    Punctuation(u8),
    End,
}

struct Lexer<'a>(&'a [u8]);

impl Lexer<'_> {
    fn next(&mut self) -> Token {
        while let Some((&byte, rest)) = self.0.split_first() {
            self.0 = rest;
            match byte {
                b' ' | b'\t' | b'\n' => {}
                b'0'..=b'9' => {
                    let mut value = u64::from(byte - b'0');
                    while let Some((&digit @ b'0'..=b'9', rest)) = self.0.split_first() {
                        self.0 = rest;
                        value = value.wrapping_mul(10).wrapping_add(u64::from(digit - b'0'));
                    }
                    return Token::Number(value);
                }
                b'"' => {
                    let end = self.0.iter().position(|&ch| ch == b'"').unwrap();
                    let key = super::checksum(&self.0[..end]);
                    self.0 = &self.0[end + 1..];
                    return Token::Key(key);
                }
                _ => return Token::Punctuation(byte),
            }
        }
        Token::End
    }
}

#[derive(Clone, Copy)]
enum Node {
    Value(u64),
    Binary(u8, usize, usize),
    Branch(usize, usize, usize),
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    current: Token,
    arena: &'a mut Vec<Node>,
}

impl Parser<'_> {
    fn take(&mut self) -> Token {
        std::mem::replace(&mut self.current, self.lexer.next())
    }

    fn accept(&mut self, ch: u8) -> bool {
        if self.current != Token::Punctuation(ch) {
            return false;
        }
        self.take();
        true
    }

    fn expect(&mut self, ch: u8) {
        assert!(self.accept(ch), "expected {}", ch as char);
    }

    fn push(&mut self, node: Node) -> usize {
        let id = self.arena.len();
        self.arena.push(node);
        id
    }

    fn expr(&mut self, min_precedence: u8) -> usize {
        let mut left = match self.take() {
            Token::Number(n) => self.push(Node::Value(n)),
            Token::Punctuation(b'{') => self.list(b'}', true),
            Token::Punctuation(b'[') => self.list(b']', false),
            token => panic!("invalid expression: {token:?}"),
        };
        while let Token::Punctuation(op) = self.current {
            let precedence = match op {
                b'?' => 1,
                b'<' => 2,
                b'+' => 3,
                b'*' => 4,
                _ => break,
            };
            if precedence < min_precedence {
                break;
            }
            self.take();
            if op == b'?' {
                let yes = self.expr(1);
                self.expect(b':');
                let no = self.expr(1);
                left = self.push(Node::Branch(left, yes, no));
            } else {
                let right = self.expr(precedence + 1);
                left = self.push(Node::Binary(op, left, right));
            }
        }
        left
    }

    fn list(&mut self, end: u8, map: bool) -> usize {
        let mut result = self.push(Node::Value(u64::from(end)));
        while !self.accept(end) {
            let mut entry = if map {
                let Token::Key(key) = self.take() else {
                    panic!("missing object key")
                };
                self.expect(b':');
                let key = self.push(Node::Value(key));
                let value = self.expr(1);
                self.push(Node::Binary(b':', key, value))
            } else {
                self.expr(1)
            };
            entry = self.push(Node::Binary(b',', result, entry));
            result = entry;
            if !self.accept(b',') {
                self.expect(end);
                break;
            }
        }
        result
    }
}

fn evaluate(arena: &[Node], at: usize) -> u64 {
    match arena[at] {
        Node::Value(n) => n,
        Node::Binary(op, left, right) => {
            let a = evaluate(arena, left);
            let b = evaluate(arena, right);
            match op {
                b'*' => a.wrapping_mul(b),
                b'+' => a.wrapping_add(b),
                b'<' => u64::from(a < b),
                _ => mix(a, b),
            }
        }
        Node::Branch(condition, yes, no) => evaluate(
            arena,
            if evaluate(arena, condition) != 0 {
                yes
            } else {
                no
            },
        ),
    }
}

pub(super) struct Scratch(Vec<Node>);

impl Scratch {
    pub fn new() -> Self {
        Self(Vec::with_capacity(RECORDS * 40))
    }

    pub fn run(&mut self, source: &Source, unit: usize) -> u64 {
        let doc = unit % DOCUMENTS;
        let mut lexer = Lexer(&source.text[source.offsets[doc]..source.offsets[doc + 1]]);
        self.0.clear();
        let first = lexer.next();
        let mut parser = Parser {
            lexer,
            current: first,
            arena: &mut self.0,
        };
        let root = parser.expr(1);
        assert_eq!(parser.current, Token::End);
        // Include the entire AST in the digest, including branches not evaluated.
        self.0.iter().fold(evaluate(&self.0, root), |digest, node| {
            let value = match *node {
                Node::Value(n) => n,
                Node::Binary(op, a, b) => mix(op.into(), mix(a as u64, b as u64)),
                Node::Branch(condition, yes, no) => {
                    mix(condition as u64, mix(yes as u64, no as u64))
                }
            };
            mix(digest, value)
        })
    }
}
