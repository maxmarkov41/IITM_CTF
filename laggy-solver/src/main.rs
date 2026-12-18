use engine::*;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

#[derive(Clone)]
struct Params { beam: usize, a_h: f64, b_holes: f64, c_bump: f64, mu: f64, d_max: f64, e_lines: f64, wells: f64 }

struct Node { g: Game, w_done: usize, cur: String, parent: usize, seg: String, score: f64 }

fn eval(g: &Game, p: &Params, acts: usize) -> f64 {
    let mut h = [0i32; W];
    let mut holes = 0;
    for x in 0..W {
        let mut seen = false;
        for y in 0..H {
            if g.board[y][x] != 0 { if !seen { h[x] = (H - y) as i32; seen = true; } }
            else if seen { holes += 1; }
        }
    }
    let agg: i32 = h.iter().sum();
    let mut bump = 0;
    for x in 0..W - 1 { bump += (h[x] - h[x + 1]).abs(); }
    let mx = *h.iter().max().unwrap();
    // cells in rows with hole: row transitions penalty (blockers over holes)
    let mut wells = 0;
    for x in 0..W {
        let l = if x == 0 { 99 } else { h[x - 1] };
        let r = if x == W - 1 { 99 } else { h[x + 1] };
        let d = (l.min(r) - h[x]).max(0);
        if d >= 3 { wells += d - 2; }
    }
    p.e_lines * g.lines as f64 - p.a_h * agg as f64 - p.b_holes * holes as f64 - p.c_bump * bump as f64
        - p.d_max * (mx.max(10) - 10) as f64 - p.wells * wells as f64 - p.mu * acts as f64
}

/// reachable placements: shortest action strings (no H) -> locked piece cells key
fn placements(g: &Game) -> Vec<String> {
    let mut tmp = g.clone();
    let start = g.cur;
    let mut seen: HashMap<(usize, i32, i32), String> = HashMap::new();
    let mut q = VecDeque::new();
    seen.insert((start.rot, start.x, start.y), String::new());
    q.push_back(start);
    let mut order = vec![start];
    while let Some(p) = q.pop_front() {
        let path = seen[&(p.rot, p.x, p.y)].clone();
        if path.len() >= 8 { continue; }
        for ch in ['L', 'R', 'X', 'Z'] {
            tmp.cur = p;
            tmp.act(ch);
            let n = tmp.cur;
            let key = (n.rot, n.x, n.y);
            if !seen.contains_key(&key) {
                seen.insert(key, format!("{}{}", path, ch));
                q.push_back(n);
                order.push(n);
            }
        }
    }
    // dedupe by landing position
    let mut land: HashMap<[(i32, i32); 4], String> = HashMap::new();
    for p in order {
        let path = &seen[&(p.rot, p.x, p.y)];
        let mut q = p;
        loop { let mut t = q; t.y += 1; if g.fits(&t) { q = t } else { break } }
        let mut cs = Game::piece_cells(&q);
        cs.sort();
        let e = land.entry(cs).or_insert_with(|| path.clone());
        if path.len() < e.len() { *e = path.clone(); }
    }
    let mut v: Vec<String> = land.into_values().map(|s| s + "H").collect();
    v.sort();
    v
}

/// apply an action string with 64-action window cuts. returns false if lost.
fn apply(n: &mut (Game, usize, String), s: &str) -> bool {
    for ch in s.chars() {
        if n.2.len() == MAX_ACTIONS_PER_WINDOW {
            n.0.end_window();
            n.1 += 1;
            n.2.clear();
            if n.0.status != Status::Playing { return n.0.status == Status::Won; }
        }
        n.2.push(ch);
        n.0.act(ch);
        if n.0.status != Status::Playing { return n.0.status == Status::Won; }
    }
    true
}

fn hash_board(g: &Game) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for r in g.board.iter() { for &c in r.iter() { h = (h ^ (c != 0) as u64).wrapping_mul(1099511628211); } }
    h = (h ^ g.cur.kind as u64).wrapping_mul(1099511628211);
    h = (h ^ (g.cur.x + 20) as u64 * 31 + g.cur.y as u64 * 7 + g.cur.rot as u64).wrapping_mul(1099511628211);
    h
}

fn plan(seed: [u8; 16], p: &Params) -> Option<Vec<String>> {
    let (g0, _, _) = Game::new(seed);
    let mut nodes: Vec<Node> = vec![Node { g: g0, w_done: 0, cur: String::new(), parent: usize::MAX, seg: String::new(), score: 0.0 }];
    // layers by locked count
    let mut layers: Vec<Vec<usize>> = vec![vec![0]; 1];
    let mut li = 0;
    while li < layers.len() {
        let mut layer = std::mem::take(&mut layers[li]);
        layer.sort_by(|&a, &b| nodes[b].score.partial_cmp(&nodes[a].score).unwrap());
        layer.truncate(p.beam);
        let mut cands: HashMap<(u64, usize, usize), usize> = HashMap::new();
        for &ni in &layer {
            let pl = placements(&nodes[ni].g);
            for s in pl {
                let mut st = (nodes[ni].g.clone(), nodes[ni].w_done, nodes[ni].cur.clone());
                let ok = apply(&mut st, &s);
                if !ok { continue; }
                let done = st.0.status == Status::Won;
                let acts = st.1 * MAX_ACTIONS_PER_WINDOW + st.2.len();
                let sc = if done { 1e9 } else { eval(&st.0, p, acts) };
                let locked = st.0.locked as usize;
                let nn = Node { g: st.0, w_done: st.1, cur: st.2, parent: ni, seg: s, score: sc };
                if done {
                    // reconstruct
                    nodes.push(nn);
                    let mut idx = nodes.len() - 1;
                    let mut chain = vec![];
                    while idx != usize::MAX { chain.push(idx); idx = nodes[idx].parent; }
                    chain.reverse();
                    let mut full = String::new();
                    for &i in &chain { full.push_str(&nodes[i].seg); }
                    return Some(cut(&full));
                }
                let key = (hash_board(&nn.g), nn.w_done, nn.cur.len());
                nodes.push(nn);
                let idx = nodes.len() - 1;
                match cands.get(&key) {
                    Some(&o) if nodes[o].score >= sc => {}
                    _ => { cands.insert(key, idx); }
                }
                let _ = locked;
            }
        }
        for (_, idx) in cands {
            let l = nodes[idx].g.locked as usize;
            if layers.len() <= l { layers.resize(l + 1, Vec::new()); }
            layers[l].push(idx);
        }
        li += 1;
    }
    None
}

/// re-cut the concatenated action string into windows of 64 exactly as apply() did.
fn cut(full: &str) -> Vec<String> {
    let mut out = vec![];
    let cs: Vec<char> = full.chars().collect();
    for ch in cs.chunks(MAX_ACTIONS_PER_WINDOW) { out.push(ch.iter().collect()); }
    out
}

fn parse_seed(h: &str) -> [u8; 16] {
    let mut s = [0u8; 16];
    for i in 0..16 { s[i] = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap(); }
    s
}

fn default_params() -> Params {
    Params { beam: 300, a_h: 0.5, b_holes: 4.0, c_bump: 0.3, mu: 0.05, d_max: 1.0, e_lines: 3.0, wells: 0.3 }
}

fn env_params() -> Params {
    let mut p = default_params();
    let f = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    p.beam = f("BEAM", p.beam as f64) as usize;
    p.a_h = f("AH", p.a_h); p.b_holes = f("BH", p.b_holes); p.c_bump = f("CB", p.c_bump);
    p.mu = f("MU", p.mu); p.d_max = f("DM", p.d_max); p.e_lines = f("EL", p.e_lines); p.wells = f("WE", p.wells);
    p
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("info") => {
            let (_, deal, scores) = Game::new(parse_seed(&args[2]));
            println!("{}", String::from_utf8(deal).unwrap());
            println!("{:?}", scores);
        }
        Some("plan") => {
            let seed = parse_seed(&args[2]);
            let p = env_params();
            match plan(seed, &p) {
                Some(w) => {
                    // verify with the engine
                    let g = replay(seed, &w);
                    assert!(g.status == Status::Won, "verification failed");
                    println!("{}", w.iter().map(|s| format!("\"{}\"", s)).collect::<Vec<_>>().join(","));
                }
                None => { println!("FAIL"); std::process::exit(2); }
            }
        }
        Some("test") => {
            let n: u32 = args[2].parse().unwrap();
            let p = env_params();
            let mut ok = 0;
            let t0 = Instant::now();
            for i in 0..n {
                let mut seed = [0u8; 16];
                let mut r = Rng::new([(i as u8).wrapping_mul(37).wrapping_add(5); 16]);
                for k in 0..2 { seed[k * 8..k * 8 + 8].copy_from_slice(&r.next().to_le_bytes()); }
                let t = Instant::now();
                let res = plan(seed, &p);
                let good = res.as_ref().map(|w| replay(seed, w).status == Status::Won).unwrap_or(false);
                if good { ok += 1; }
                eprintln!("seed {} -> {} ({:.1}s) windows={}", i, good, t.elapsed().as_secs_f64(), res.map(|w| w.len()).unwrap_or(0));
            }
            println!("success {}/{} in {:.1}s", ok, n, t0.elapsed().as_secs_f64());
        }
        _ => eprintln!("usage: planner info|plan <seedhex> | test <n>"),
    }
}
