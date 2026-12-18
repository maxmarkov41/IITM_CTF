//! Laggy Tetris rules engine. Pure and deterministic: (seed, windows) -> state.
//! This crate is the single source of truth for the game rules.

use std::collections::VecDeque;

pub const W: usize = 10;
pub const H: usize = 20;

/// Tunable rules in one place.
pub const TARGET_LINES: u32 = 50;
pub const MAX_WINDOWS: usize = 15; // 15 * 2s = 30s
pub const MAX_ACTIONS_PER_WINDOW: usize = 64;
pub const GARBAGE_EVERY: usize = 2; // a garbage row after every 2nd window
pub const OPENING_BAGS: usize = 6;
pub const LEAKED_SCORES: usize = 4; // raw generator outputs shown as the cabinet's high-score table
pub const WINDOW_MS: u64 = 2000;

pub const PIECES: &[u8; 7] = b"IJLOSTZ";

/// xorshift128+ (Vigna). Output is s0 + s1.
#[derive(Clone)]
pub struct Rng {
    s: [u64; 2],
}

impl Rng {
    pub fn new(seed: [u8; 16]) -> Rng {
        let a = u64::from_le_bytes(seed[0..8].try_into().unwrap());
        let b = u64::from_le_bytes(seed[8..16].try_into().unwrap());
        let mut s = [a, b];
        if s == [0, 0] {
            s = [1, 2];
        }
        Rng { s }
    }
    pub fn next(&mut self) -> u64 {
        let mut s1 = self.s[0];
        let s0 = self.s[1];
        self.s[0] = s0;
        s1 ^= s1 << 23;
        self.s[1] = s1 ^ s0 ^ (s1 >> 18) ^ (s0 >> 5);
        self.s[1].wrapping_add(s0)
    }
    /// Uniform-ish integer in 0..n using the top 53 bits of the output.
    pub fn below(&mut self, n: u64) -> u64 {
        ((self.next() >> 11) * n) >> 53
    }
}

/// Cells of each piece in rotation 0, (x, y) inside an n×n box (y down).
fn base_cells(kind: usize) -> (&'static [(i32, i32); 4], i32) {
    match kind {
        0 => (&[(0, 1), (1, 1), (2, 1), (3, 1)], 4), // I
        1 => (&[(0, 0), (0, 1), (1, 1), (2, 1)], 3), // J
        2 => (&[(2, 0), (0, 1), (1, 1), (2, 1)], 3), // L
        3 => (&[(1, 0), (2, 0), (1, 1), (2, 1)], 4), // O
        4 => (&[(1, 0), (2, 0), (0, 1), (1, 1)], 3), // S
        5 => (&[(1, 0), (0, 1), (1, 1), (2, 1)], 3), // T
        _ => (&[(0, 0), (1, 0), (1, 1), (2, 1)], 3), // Z
    }
}

fn cells(kind: usize, rot: usize) -> [(i32, i32); 4] {
    let (base, n) = base_cells(kind);
    let mut c = *base;
    if kind == 3 {
        return c; // O never changes
    }
    for _ in 0..rot {
        for p in c.iter_mut() {
            *p = (n - 1 - p.1, p.0);
        }
    }
    c
}

// SRS kick tables, (dx, dy) with y UP as in the guideline; converted on use.
// index: from*2 + (0 = clockwise, 1 = counter-clockwise)
const KICK_JLSTZ: [[(i32, i32); 5]; 8] = [
    [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)], // 0->1
    [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],    // 0->3
    [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],     // 1->2
    [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],     // 1->0
    [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],    // 2->3
    [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)], // 2->1
    [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],  // 3->0
    [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],  // 3->2
];
const KICK_I: [[(i32, i32); 5]; 8] = [
    [(0, 0), (-2, 0), (1, 0), (-2, -1), (1, 2)], // 0->1
    [(0, 0), (-1, 0), (2, 0), (-1, 2), (2, -1)], // 0->3
    [(0, 0), (-1, 0), (2, 0), (-1, 2), (2, -1)], // 1->2
    [(0, 0), (2, 0), (-1, 0), (2, 1), (-1, -2)], // 1->0
    [(0, 0), (2, 0), (-1, 0), (2, 1), (-1, -2)], // 2->3
    [(0, 0), (1, 0), (-2, 0), (1, -2), (-2, 1)], // 2->1
    [(0, 0), (1, 0), (-2, 0), (1, -2), (-2, 1)], // 3->0
    [(0, 0), (-2, 0), (1, 0), (-2, -1), (1, 2)], // 3->2
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: usize,
    pub rot: usize,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Playing,
    Won,
    Lost,
}

#[derive(Clone)]
pub struct Game {
    /// 0 empty, 1..=7 locked piece, 8 garbage
    pub board: [[u8; W]; H],
    rng: Rng,
    queue: VecDeque<u8>,
    pub cur: Piece,
    pub lines: u32,
    pub windows: usize,
    pub garbage: u32,
    pub locked: u32,
    pub status: Status,
    /// Why the game was lost (empty unless Lost).
    pub reason: &'static str,
}

impl Game {
    /// Returns the game, the opening deal (first OPENING_BAGS bags) and the high-score table.
    /// The stream starts with LEAKED_SCORES outputs (top 52 bits shown), then the opening bags.
    pub fn new(seed: [u8; 16]) -> (Game, Vec<u8>, Vec<u64>) {
        let mut rng = Rng::new(seed);
        let scores: Vec<u64> = (0..LEAKED_SCORES).map(|_| rng.next() >> 12).collect();
        let mut queue = VecDeque::new();
        for _ in 0..OPENING_BAGS {
            for p in bag(&mut rng) {
                queue.push_back(p);
            }
        }
        let deal: Vec<u8> = queue.iter().map(|&k| PIECES[k as usize]).collect();
        let mut g = Game {
            board: [[0; W]; H],
            rng,
            queue,
            cur: Piece { kind: 0, rot: 0, x: 3, y: 0 },
            lines: 0,
            windows: 0,
            garbage: 0,
            locked: 0,
            status: Status::Playing,
            reason: "",
        };
        g.spawn();
        (g, deal, scores)
    }

    fn spawn(&mut self) {
        if self.queue.is_empty() {
            for p in bag(&mut self.rng) {
                self.queue.push_back(p);
            }
        }
        let kind = self.queue.pop_front().unwrap() as usize;
        self.cur = Piece { kind, rot: 0, x: 3, y: 0 };
        if !self.fits(&self.cur) {
            self.lose("top-out: no room for the next piece to spawn");
        }
    }

    fn lose(&mut self, why: &'static str) {
        self.status = Status::Lost;
        self.reason = why;
    }

    pub fn fits(&self, p: &Piece) -> bool {
        for (cx, cy) in cells(p.kind, p.rot) {
            let (x, y) = (p.x + cx, p.y + cy);
            if x < 0 || x >= W as i32 || y < 0 || y >= H as i32 {
                return false;
            }
            if self.board[y as usize][x as usize] != 0 {
                return false;
            }
        }
        true
    }

    pub fn piece_cells(p: &Piece) -> [(i32, i32); 4] {
        let c = cells(p.kind, p.rot);
        [
            (p.x + c[0].0, p.y + c[0].1),
            (p.x + c[1].0, p.y + c[1].1),
            (p.x + c[2].0, p.y + c[2].1),
            (p.x + c[3].0, p.y + c[3].1),
        ]
    }

    fn try_move(&mut self, dx: i32, dy: i32) -> bool {
        let mut p = self.cur;
        p.x += dx;
        p.y += dy;
        if self.fits(&p) {
            self.cur = p;
            true
        } else {
            false
        }
    }

    fn rotate(&mut self, cw: bool) {
        if self.cur.kind == 3 {
            return;
        }
        let from = self.cur.rot;
        let to = if cw { (from + 1) % 4 } else { (from + 3) % 4 };
        let idx = from * 2 + if cw { 0 } else { 1 };
        let table = if self.cur.kind == 0 { &KICK_I } else { &KICK_JLSTZ };
        for &(kx, ky) in table[idx].iter() {
            let p = Piece { kind: self.cur.kind, rot: to, x: self.cur.x + kx, y: self.cur.y - ky };
            if self.fits(&p) {
                self.cur = p;
                return;
            }
        }
    }

    fn lock(&mut self) {
        self.locked += 1;
        for (x, y) in Game::piece_cells(&self.cur) {
            self.board[y as usize][x as usize] = self.cur.kind as u8 + 1;
        }
        // clear full rows
        let mut cleared = 0;
        let mut y = H as i32 - 1;
        while y >= 0 {
            if self.board[y as usize].iter().all(|&c| c != 0) {
                for r in (1..=y as usize).rev() {
                    self.board[r] = self.board[r - 1];
                }
                self.board[0] = [0; W];
                cleared += 1;
            } else {
                y -= 1;
            }
        }
        self.lines += cleared;
        if self.lines >= TARGET_LINES {
            self.status = Status::Won;
            return;
        }
        self.spawn();
    }

    fn add_garbage(&mut self) {
        let hole = self.rng.below(W as u64) as usize;
        if self.board[0].iter().any(|&c| c != 0) {
            self.lose("top-out: a garbage row pushed the stack over the top");
            return;
        }
        for r in 0..H - 1 {
            self.board[r] = self.board[r + 1];
        }
        let mut row = [8u8; W];
        row[hole] = 0;
        self.board[H - 1] = row;
        self.garbage += 1;
        if !self.fits(&self.cur) {
            let mut p = self.cur;
            p.y -= 1;
            if self.fits(&p) {
                self.cur = p;
            } else {
                self.lose("top-out: a garbage row crushed the active piece");
            }
        }
    }

    /// Apply a single action to the active piece.
    pub fn act(&mut self, ch: char) {
        if self.status != Status::Playing {
            return;
        }
        match ch {
            'L' => {
                self.try_move(-1, 0);
            }
            'R' => {
                self.try_move(1, 0);
            }
            'X' => self.rotate(true),
            'Z' => self.rotate(false),
            'D' => {
                self.try_move(0, 1);
            }
            'H' => {
                while self.try_move(0, 1) {}
                self.lock();
            }
            _ => {}
        }
    }

    /// Window flush: gravity, garbage, window accounting.
    pub fn end_window(&mut self) {
        if self.status != Status::Playing {
            return;
        }
        if !self.try_move(0, 1) {
            self.lock();
            if self.status != Status::Playing {
                return;
            }
        }
        self.windows += 1;
        if self.windows % GARBAGE_EVERY == 0 {
            self.add_garbage();
            if self.status != Status::Playing {
                return;
            }
        }
        if self.windows >= MAX_WINDOWS {
            self.lose("timeout: the cabinet got bored (all windows used before reaching the target)");
        }
    }

    /// Execute one lag window: all queued actions in order, then gravity.
    pub fn apply_window(&mut self, actions: &str) {
        for ch in actions.chars() {
            self.act(ch);
            if self.status != Status::Playing {
                return;
            }
        }
        self.end_window();
    }
}

fn bag(rng: &mut Rng) -> [u8; 7] {
    let mut b = [0u8, 1, 2, 3, 4, 5, 6];
    for i in (1..7).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        b.swap(i, j);
    }
    b
}

/// Validate shape of a replay before running it; the message says exactly what is wrong.
pub fn check_windows(windows: &[String]) -> Result<(), String> {
    if windows.len() > MAX_WINDOWS {
        return Err(format!("too many windows: got {}, the maximum is {}", windows.len(), MAX_WINDOWS));
    }
    for (i, w) in windows.iter().enumerate() {
        if w.len() > MAX_ACTIONS_PER_WINDOW {
            return Err(format!(
                "window {} has {} actions, the maximum is {} per window",
                i + 1,
                w.len(),
                MAX_ACTIONS_PER_WINDOW
            ));
        }
        if let Some((pos, c)) = w.char_indices().find(|(_, c)| !"LRXZDH".contains(*c)) {
            return Err(format!(
                "window {} contains invalid action {:?} at position {}; allowed actions are L R X Z D H",
                i + 1,
                c,
                pos + 1
            ));
        }
    }
    Ok(())
}

/// Replay all windows from scratch.
pub fn replay(seed: [u8; 16], windows: &[String]) -> Game {
    let (mut g, _, _) = Game::new(seed);
    for w in windows {
        g.apply_window(w);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_is_permutation() {
        let mut r = Rng::new([7; 16]);
        for _ in 0..100 {
            let mut b = bag(&mut r);
            b.sort();
            assert_eq!(b, [0, 1, 2, 3, 4, 5, 6]);
        }
    }

    #[test]
    fn rng_vector() {
        // state (1,2): fixed reference values, mirrored in solver/
        let mut s = [0u8; 16];
        s[0] = 1;
        s[8] = 2;
        let mut r = Rng::new(s);
        assert_eq!(r.next(), 8388645);
    }

    /// Cheat-resistance: whatever the input, cells are conserved, the live piece never overlaps,
    /// and a win needs at least 125 locked pieces (50 lines * 10 cells / 4).
    #[test]
    fn fuzz_invariants() {
        let mut r = Rng::new([42; 16]);
        let acts = b"LRXZDHHH";
        let mut wins = 0;
        for game in 0..3000u32 {
            let mut seed = [0u8; 16];
            seed[..4].copy_from_slice(&game.to_le_bytes());
            let (mut g, _, _) = Game::new(seed);
            for _ in 0..MAX_WINDOWS {
                let n = r.below(65) as usize;
                let w: String = (0..n).map(|_| acts[r.below(acts.len() as u64) as usize] as char).collect();
                g.apply_window(&w);
                let cells: i64 = g.board.iter().flatten().filter(|&&c| c != 0).count() as i64;
                assert_eq!(cells, 4 * g.locked as i64 + 9 * g.garbage as i64 - 10 * g.lines as i64 - if g.status == Status::Won { 0 } else { 0 });
                if g.status == Status::Playing {
                    assert!(g.fits(&g.cur));
                }
                if g.status != Status::Playing {
                    break;
                }
            }
            if g.status == Status::Won {
                wins += 1;
                assert!(g.locked >= 125);
            }
        }
        assert_eq!(wins, 0, "random play must never win");
    }

    #[test]
    fn hard_drops_stack_and_deterministic() {
        let seed = [9u8; 16];
        let w: Vec<String> = vec!["HHHHHH".into(); 3];
        let a = replay(seed, &w);
        let b = replay(seed, &w);
        assert_eq!(a.board, b.board);
        assert_eq!(a.windows, b.windows);
    }

    #[test]
    fn i_piece_rotates_in_open_space() {
        let (mut g, _, _) = Game::new([3u8; 16]);
        g.cur = Piece { kind: 0, rot: 0, x: 3, y: 5 };
        g.apply_window("X");
        assert_eq!(g.cur.rot, 1);
    }
}
