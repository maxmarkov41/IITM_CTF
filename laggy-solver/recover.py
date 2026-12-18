import sys, time
from z3 import BitVec, BitVecVal, Solver, Extract, LShR, sat, simplify

M = (1 << 64) - 1

def recover(scores):
    """scores: outputs >> 12 of xorshift128+ (s0+s1), first 4 outputs from the initial state.
    returns (a, b) = initial s[0], s[1] (the seed words, little endian)."""
    a, b = BitVec('a', 64), BitVec('b', 64)
    s0, s1 = a, b
    sol = Solver()
    for sc in scores:
        x = s0          # s1 in the Rust code
        y = s1          # s0 in the Rust code
        x = x ^ (x << 23)
        new = x ^ y ^ LShR(x, 18) ^ LShR(y, 5)
        out = new + y
        sol.add(LShR(out, 12) == BitVecVal(sc, 64))
        s0, s1 = y, new
    assert sol.check() == sat
    m = sol.model()
    return m[a].as_long(), m[b].as_long()

def seed_hex(a, b):
    return (a.to_bytes(8, 'little') + b.to_bytes(8, 'little')).hex()

if __name__ == '__main__':
    scores = [int(x) for x in sys.argv[1:5]]
    t = time.time()
    a, b = recover(scores)
    print(seed_hex(a, b))
    print('recovered in %.2fs' % (time.time() - t), file=sys.stderr)
