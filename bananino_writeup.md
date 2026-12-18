## misc/Bananino — 220 pts

**Challenge:** A stripped 64-bit Linux ELF, `bananino`, asks for a 12-character license key. A correct key makes the binary print the flag itself. No server involved.

**TL;DR:** Reverse the key validation (a linear recurrence over bytes + an XOR checksum), recover the unique key `R3V3RS3M4NGO`, feed it to the binary, get the flag.

### Analysis

Disassembling (`objdump -d -M intel`) shows `main` performing four checks on the input:

1. **Length/charset:** input must be exactly 12 chars, each in `[A-Z0-9]`. A helper function returns true only for `0x41-0x5A` or `0x30-0x39`.
2. **Recurrence:** for `i = 0..10`, the code computes `3*key[i] + key[i+1]` (mod 256) and compares it against `T[i]`, an 11-byte table in `.rodata` at `0x2020`:
   ```
   29 ef 35 eb 49 2c e6 1b ea 31 24
   ```
3. **Checksum:** XOR of all 12 key bytes must equal `0x09`.
4. On success it decodes 32 bytes `C` (at `0x2040`) as:
   `flag[i] = C[i] XOR key[i mod 12] XOR (7*i mod 256)` and prints the result.

### Key recovery

The recurrence is forward-deterministic: each `key[i+1] = (T[i] - 3*key[i]) mod 256`, so the whole key is determined by `key[0]`. Brute-forcing `key[0]` over the 36 allowed characters and filtering by (a) all derived bytes staying in `[A-Z0-9]` and (b) the XOR checksum `== 0x09` leaves exactly one candidate:

```
key[0] = 'R'  ->  R3V3RS3M4NGO
```

### Verification

```
$ chmod +x bananino && ./bananino
Enter license key: R3V3RS3M4NGO
License accepted. Your reward: Shaastra{k3y_g3n_m4k3s_m3_d1zzy}
```

**Flag:** `Shaastra{k3y_g3n_m4k3s_m3_d1zzy}`
