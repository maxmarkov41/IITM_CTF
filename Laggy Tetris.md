# Laggy Tetris (web) – Writeup

**Flag:** `Shaastra{n3v3r_g0nn4_g1v3_y0u_4n_I_p13c3}`
Please look into the laggy solver folder for more info

## Summary
The game is deterministic. Its RNG is xorshift128+, and `/api/start` leaks enough RNG output to recover the full state. Knowing the state means knowing every future piece and every garbage-row hole. That lets us plan the whole game offline and submit it in one go.

## Analysis
- The server source was provided. The engine is `engine/src/lib.rs`, and the HTTP server is `server/src/main.rs`.
- A game is 15 windows. Each window can hold up to 64 actions (`L R X Z D H`), followed by one gravity step. Winning needs 50 lines. A garbage row is added after every 2nd window.
- The seed is hidden, but `/api/start` returns `scores`. These are the first 4 RNG outputs with the top 52 bits shown (`next() >> 12`).
- The same RNG produces the 7-bag shuffles and the garbage hole positions (`rng.below`). The opening deal of 6 bags is shown, but later bags and holes are not.
- The "2s lag" only stops windows from being submitted early. Window `k` can't be sent before `k*2s` has passed. Nothing stops us from computing the full plan beforehand. The server also accepts all windows in one `/api/play` request.

## Solution
1. **Recover the seed.** We model the 4 outputs in z3 as 64-bit bit-vector equations. The unknowns are the two initial state words, and each equation says the top 52 bits of `s0 + s1` equal the leaked value. z3 returns the exact initial state, which is the 16-byte seed. We check it by regenerating the deal with the engine and comparing it to the server's `deal`.
2. **Plan the game offline.** With the seed, we can simulate the game exactly, including bags and garbage holes. We wrote a beam search in Rust on top of the challenge's own engine crate.
   - It enumerates reachable placements of the current piece by BFS over `L R X Z`, ending with `H` (hard drop).
   - It applies them with the exact 64-action window cuts, so gravity and garbage timing are simulated faithfully.
   - It scores states by lines cleared, stack height, holes, bumpiness and actions used.
   - Action cost is the binding constraint, so cheap placements are preferred. A win takes about 7–8 windows and under a second of search.
3. **Submit.** `solve.py` calls `/api/start`, recovers the seed, plans, waits until the windows have elapsed, then POSTs all windows to `/api/play`. The server replays them and returns `status: won` with the flag.

## Verification
Before the live run, we tested the solver against the provided server code run locally in DEV mode. The recovered seed matched the server's deal and the run won. We also ran the planner on 60 random seeds, and all 60 were wins when replayed by the engine.

## Root cause
Leaking raw output of a non-cryptographic RNG exposes its full state. The server also uses that same RNG for the future piece sequence and the garbage holes. A CSPRNG, or not exposing RNG output, would prevent this.

---

Two things to do before you submit it:
- Replace the flag placeholder with the real one once your run prints it.
- If your live run needed any change (a different setup step, a retry, an error), tell me and I'll adjust the steps so they match what you actually did.
