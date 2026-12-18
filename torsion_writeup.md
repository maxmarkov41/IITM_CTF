# Torsion (misc)

- **Flag:** `Shaastra{s3lf_r3wr1t1ng_0pc0d3s}`
- **Files:** `README.md`, `torsion.bf`, `befunge.py` (inside `!torsion.zip`)

## Analysis

Inspecting `torsion.bf` alongside the reference interpreter `befunge.py` showed that the program is a self-modifying Befunge-93 flag checker on an 80×25 torus:

1. **Input & Target Encoding:** The program reads 32 bytes into row 1 (`g[1][1..32]`). The 32 expected output values are stored across rows 2 and 3 as nibble pairs offset from `'A'` (65):
   $$\text{target}[i] = (g[2][i+1] - 65) \cdot 16 + (g[3][i+1] - 65)$$
2. **Code-Dependent PRNG:** A state variable $s$ is initialized to $137$ and updated for $t = 0, \dots, 127$ ($i = t \bmod 32$) by sampling unmodified instructions from rows `6`, `7`, and `9`:
   $$xx = (s + 3i + \lfloor t/32 \rfloor) \bmod 79, \quad r = s \bmod 3, \quad yy = 6 + r + \lfloor r/2 \rfloor$$
   $$s_{t} = (7 \cdot s_{t-1} + g[yy][xx]) \bmod 251$$
   Because these grid characters are mixed into $s$, patching those rows breaks verification.
3. **Self-Modifying Update:** At each step $t$, the checker updates `buf[i]` modulo the prime $251$:
   $$v_t = (m_t \cdot \text{buf}[i] + \sigma_t \cdot \text{prev} \cdot \text{nxt} + s_t) \bmod 251$$
   and rewrites two cells in its own code: the multiplier digit $m_{t+1} = 1 + (v_t \bmod 9)$ at `(8, 10)` and the sign operator $\sigma_{t+1}$ (`+` if $v_t$ is even, `-` if odd) at `(4, 11)`.

## Solution

Since $251$ is prime and each step's multiplier $m_t$ and sign $\sigma_t$ depend only on the previous output $v_{t-1}$ (stored at `buf[(i - 1) % 32]`), the 128 rounds are uniquely invertible backwards from $t = 127$ down to $0$:

$$\text{buf}[i] = (v_t - \sigma_t \cdot \text{prev} \cdot \text{nxt} - s_t) \cdot m_t^{-1} \bmod 251$$

We ran a Python script directly against `!torsion.zip` to compute `s_list`, invert all 128 steps from the target array in rows 2–3, and verify the recovered bytes with `befunge.py`'s unmodified `run()` function:

```python
import glob, zipfile, types

zpath = glob.glob('*torsion.zip')[0]
with zipfile.ZipFile(zpath) as z:
    bf_src = z.read('torsion.bf').decode()
    py_src = z.read('befunge.py').decode()

mod = types.ModuleType('befunge')
exec(py_src, mod.__dict__)

g = mod.load(bf_src)
buf = [(g[2][i + 1] - 65) * 16 + (g[3][i + 1] - 65) for i in range(32)]

s = 137
s_list = []
for t in range(128):
    i = t % 32
    xx = (s + 3 * i + t // 32) % 79
    r = s % 3
    yy = 6 + r + r // 2
    s = (7 * s + g[yy][xx]) % 251
    s_list.append(s)

for t in range(127, -1, -1):
    i = t % 32
    prev = buf[(i - 1) % 32]
    nxt = buf[(i + 1) % 32]
    m = 3 if t == 0 else 1 + (prev % 9)
    sign = 1 if (t == 0 or prev % 2 == 0) else -1
    buf[i] = ((buf[i] - sign * prev * nxt - s_list[t]) * pow(m, -1, 251)) % 251

flag = ''.join(chr(b) for b in buf)
print("Bytes:", buf)
print("Flag:", flag)
print("Verify:", repr(mod.run(bf_src, flag)))
```

## Result

The script recovered:
- **Bytes:** `[83, 104, 97, 97, 115, 116, 114, 97, 123, 115, 51, 108, 102, 95, 114, 51, 119, 114, 49, 116, 49, 110, 103, 95, 48, 112, 99, 48, 100, 51, 115, 125]`
- **Flag:** `Shaastra{s3lf_r3wr1t1ng_0pc0d3s}`
- **Verify:** `'Correct!'`