#!/usr/bin/env python3
"""Recover the vault plaintext from the affine AES-like cipher."""

from pathlib import Path
import ctaes

BLOCK_SIZE = 16
N_BITS = BLOCK_SIZE * 8
MASK_128 = (1 << N_BITS) - 1


def xor_bytes(a: bytes, b: bytes) -> bytes:
    if len(a) != len(b):
        raise ValueError("XOR operands must have equal length")
    return bytes(x ^ y for x, y in zip(a, b))


def pkcs7_pad(data: bytes, block_size: int = BLOCK_SIZE) -> bytes:
    amount = block_size - (len(data) % block_size)
    return data + bytes([amount]) * amount


def pkcs7_unpad(data: bytes, block_size: int = BLOCK_SIZE) -> bytes:
    if not data:
        raise ValueError("Cannot unpad empty data")
    amount = data[-1]
    if not 1 <= amount <= block_size:
        raise ValueError("Invalid PKCS#7 padding length")
    if data[-amount:] != bytes([amount]) * amount:
        raise ValueError("Invalid PKCS#7 padding bytes")
    return data[:-amount]


def split_blocks(data: bytes, block_size: int = BLOCK_SIZE):
    if len(data) % block_size:
        raise ValueError("Input length is not a whole number of blocks")
    return [data[i:i + block_size] for i in range(0, len(data), block_size)]


# Use an all-zero temporary key to evaluate the key-independent linear part.
zero_round_keys = ctaes.expand_key(bytes(BLOCK_SIZE))


def encrypt_zero_key(block: bytes) -> bytes:
    if len(block) != BLOCK_SIZE:
        raise ValueError("encrypt_block expects exactly 16 bytes")
    return ctaes.encrypt_block(block, zero_round_keys)


zero_block = bytes(BLOCK_SIZE)
E0_zero = encrypt_zero_key(zero_block)

# Build columns of L(P) = E_0(P) XOR E_0(0).
columns = []
for input_bit in range(N_BITS):
    basis = bytearray(BLOCK_SIZE)
    basis[input_bit // 8] = 1 << (input_bit % 8)
    image = xor_bytes(encrypt_zero_key(bytes(basis)), E0_zero)
    columns.append(int.from_bytes(image, "little"))


def apply_linear(block: bytes) -> bytes:
    if len(block) != BLOCK_SIZE:
        raise ValueError("L expects exactly 16 bytes")
    x = int.from_bytes(block, "little")
    y = 0
    while x:
        least_set_bit = x & -x
        input_bit = least_set_bit.bit_length() - 1
        y ^= columns[input_bit]
        x ^= least_set_bit
    return y.to_bytes(BLOCK_SIZE, "little")


# Convert columns into rows of A and compute A^(-1) over GF(2).
matrix_rows = []
for output_bit in range(N_BITS):
    row = 0
    for input_bit, column in enumerate(columns):
        if (column >> output_bit) & 1:
            row |= 1 << input_bit
    matrix_rows.append(row)

augmented = [matrix_rows[r] | (1 << (N_BITS + r)) for r in range(N_BITS)]
rank = 0
for column in range(N_BITS):
    pivot = next((r for r in range(column, N_BITS)
                  if (augmented[r] >> column) & 1), None)
    if pivot is None:
        continue
    augmented[column], augmented[pivot] = augmented[pivot], augmented[column]
    for row in range(N_BITS):
        if row != column and ((augmented[row] >> column) & 1):
            augmented[row] ^= augmented[column]
    rank += 1

if rank != N_BITS:
    raise RuntimeError(f"L is not invertible: rank {rank}/{N_BITS}")

for row in range(N_BITS):
    if (augmented[row] & MASK_128) != (1 << row):
        raise RuntimeError("Gauss-Jordan reduction did not produce identity")

inverse_rows = [augmented[r] >> N_BITS for r in range(N_BITS)]


def parity(value: int) -> int:
    return value.bit_count() & 1


def apply_inverse(block: bytes) -> bytes:
    if len(block) != BLOCK_SIZE:
        raise ValueError("L inverse expects exactly 16 bytes")
    y = int.from_bytes(block, "little")
    x = 0
    for input_bit, inverse_row in enumerate(inverse_rows):
        if parity(inverse_row & y):
            x |= 1 << input_bit
    return x.to_bytes(BLOCK_SIZE, "little")


for input_bit in range(N_BITS):
    basis = bytearray(BLOCK_SIZE)
    basis[input_bit // 8] = 1 << (input_bit % 8)
    basis = bytes(basis)
    if apply_inverse(apply_linear(basis)) != basis:
        raise RuntimeError(f"Inverse check failed for basis bit {input_bit}")

print(f"[+] Linear transformation rank: {rank}/{N_BITS}")

# Recover the fixed affine offset from every known memo block.
memo = Path("memo.txt").read_bytes()
memo_ciphertext = Path("memo.txt.enc").read_bytes()
memo_padded = pkcs7_pad(memo)
memo_plain_blocks = split_blocks(memo_padded)
memo_cipher_blocks = split_blocks(memo_ciphertext)
if len(memo_plain_blocks) != len(memo_cipher_blocks):
    raise ValueError("Memo plaintext/ciphertext block counts do not match")

offsets = {
    xor_bytes(c, apply_linear(p))
    for p, c in zip(memo_plain_blocks, memo_cipher_blocks)
}
if len(offsets) != 1:
    raise RuntimeError("Memo blocks do not share one affine offset")
affine_offset = next(iter(offsets))

print(f"[+] Public memo blocks checked: {len(memo_plain_blocks)}")
print(f"[+] Unique affine offsets: {len(offsets)}")
print(f"[+] Recovered affine offset: {affine_offset.hex()}")

# Decrypt each vault block as L^(-1)(C XOR B_K).
vault_ciphertext = Path("vault.txt.enc").read_bytes()
vault_cipher_blocks = split_blocks(vault_ciphertext)
raw_plaintext = bytearray()
for block_number, cipher_block in enumerate(vault_cipher_blocks):
    linear_output = xor_bytes(cipher_block, affine_offset)
    plain_block = apply_inverse(linear_output)
    if apply_linear(plain_block) != linear_output:
        raise RuntimeError(f"Block {block_number} failed inverse verification")
    raw_plaintext.extend(plain_block)

plaintext = pkcs7_unpad(bytes(raw_plaintext))
print(f"[+] Vault ciphertext blocks decrypted: {len(vault_cipher_blocks)}")
print("[+] PKCS#7 padding: valid")
print("\n===== Vault plaintext =====")
print(plaintext.decode("utf-8"))
