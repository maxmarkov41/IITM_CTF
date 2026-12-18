#!/usr/bin/env python3
import csv
from pathlib import Path
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

ROOT = Path(__file__).resolve().parent

# GF(2^8) using AES's irreducible polynomial x^8+x^4+x^3+x+1 (0x11b).
def gmul(a: int, b: int) -> int:
    out = 0
    while b:
        if b & 1:
            out ^= a
        a <<= 1
        if a & 0x100:
            a ^= 0x11B
        b >>= 1
    return out


def gpow(a: int, n: int) -> int:
    out = 1
    while n:
        if n & 1:
            out = gmul(out, a)
        a = gmul(a, a)
        n >>= 1
    return out


def ginv(a: int) -> int:
    if a == 0:
        raise ZeroDivisionError("zero has no multiplicative inverse")
    return gpow(a, 254)  # a^-1 = a^254 for nonzero a in GF(256)


def read_shares(filename: str, expected_x: int):
    with (ROOT / filename).open(newline="") as f:
        rows = list(csv.DictReader(f))

    result = {}
    for row in rows:
        hour = int(row["hour"])
        x = int(row["x"])
        if x != expected_x:
            raise ValueError(f"{filename}: expected x={expected_x}, got x={x}")
        if hour in result:
            raise ValueError(f"{filename}: duplicate hour {hour}")
        result[hour] = bytes.fromhex(row["share"])
    return result


meera = read_shares("shares_meera.csv", expected_x=2)
kabir = read_shares("shares_kabir.csv", expected_x=5)

if meera.keys() != kabir.keys():
    raise ValueError("The two files do not contain matching hourly deals")
if len(meera) != 1080:
    raise ValueError(f"Expected 1080 deals, found {len(meera)}")
if any(len(v) != 32 for v in meera.values()) or any(len(v) != 32 for v in kabir.values()):
    raise ValueError("Every share must contain 32 bytes")

# Coefficient matrix for the x=2 and x=5 evaluations:
#       [[0x02, 0x04], [0x05, 0x11]]
# Its determinant is 0x36 in GF(256).
det = gmul(0x02, 0x11) ^ gmul(0x04, 0x05)
if det != 0x36:
    raise RuntimeError(f"Unexpected determinant: {det:#x}")
inv_det = ginv(det)

recovered_key = bytearray()
for pos in range(32):
    possible = set(range(256))

    for hour in sorted(meera):
        y2 = meera[hour][pos]
        y5 = kabir[hour][pos]
        survivors = set()

        for s in possible:
            r2 = y2 ^ s
            r5 = y5 ^ s

            # Inverse-matrix solution for the two unknown coefficients.
            a = gmul(gmul(0x11, r2) ^ gmul(0x04, r5), inv_det)
            b = gmul(gmul(0x05, r2) ^ gmul(0x02, r5), inv_det)

            # The challenge's generator guarantees a != 0 and b != 0.
            if a != 0 and b != 0:
                survivors.add(s)

        possible = survivors
        if not possible:
            raise RuntimeError(f"No candidate remains for key byte {pos}")

    if len(possible) != 1:
        raise RuntimeError(
            f"Key byte {pos} is ambiguous: {sorted(possible)}"
        )
    recovered_key.append(next(iter(possible)))

key = bytes(recovered_key)
print("Recovered AES-256 key:", key.hex())

# vault.enc layout from quorum.py: 12-byte nonce || 16-byte GCM tag || ciphertext.
blob = (ROOT / "vault.enc").read_bytes()
if len(blob) < 28:
    raise ValueError("vault.enc is too short")
nonce = blob[:12]
tag = blob[12:28]
ciphertext = blob[28:]

# AESGCM expects ciphertext followed by the tag. decrypt() verifies the tag.
plaintext = AESGCM(key).decrypt(nonce, ciphertext + tag, None)
print("AES-GCM authentication: OK")
print(plaintext.decode("utf-8"))
