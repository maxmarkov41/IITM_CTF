# Constant Time — Shaastra CTF Writeup

**Category:** Crypto  
**Challenge:** `crypto/Constant Time`  
**Flag:** `Shaastra{no.inverse.no.nonlinearity.no.secret.a6d3}`

## 1. Challenge files

The challenge archive contains:

| File | Purpose |
|---|---|
| `ctaes.py` | The custom AES-like implementation |
| `memo.txt` | Public plaintext memo (known plaintext) |
| `memo.txt.enc` | The memo encrypted with the challenge key |
| `vault.txt.enc` | The encrypted vault message |

The challenge says the key is gone, but both the public memo and the vault ciphertext remain. Both were encrypted using the same key and library.

The key insight is that the modified cipher is not nonlinear AES anymore. The implementation removed the multiplicative-inversion part of the AES S-box and retained only its affine bit transformation. This makes the complete block cipher an **affine function of the plaintext**. The known plaintext/ciphertext pair therefore lets us remove the key-dependent constant, after which we can invert the remaining fixed linear transformation to decrypt the vault. We do not need to recover the AES key.

## 2. Inspecting the implementation

The critical function in `ctaes.py` is:

```python
def sbox(x):
    # AES affine transform
    return x ^ rotl8(x, 1) ^ rotl8(x, 2) ^ rotl8(x, 3) ^ rotl8(x, 4) ^ 0x63
```

A real AES S-box is constructed in two stages:

1. Take the multiplicative inverse of the byte in `GF(2^8)` (with zero handled specially).
2. Apply the affine bit transformation and XOR `0x63`.

This challenge removed stage 1. The implemented S-box is only:

\[
S(x)=A(x)\oplus 0x63
\]

where

\[
A(x)=x\oplus \operatorname{rotl}_8(x,1)
\oplus \operatorname{rotl}_8(x,2)
\oplus \operatorname{rotl}_8(x,3)
\oplus \operatorname{rotl}_8(x,4).
\]

Rotations, XOR, `ShiftRows`, and `MixColumns` are all linear operations over `GF(2)`; the `0x63` term and round-key additions contribute constants. The key schedule also uses this same affine S-box. For a fixed key, every round key is therefore fixed, and the complete encryption function has the form:

\[
\boxed{E_K(P)=L(P)\oplus B_K}
\]

Here:

- `P` is a 128-bit plaintext block.
- `K` is the fixed encryption key.
- `L` is a fixed 128-bit-to-128-bit linear transformation over `GF(2)`.
- `B_K` is a 128-bit constant that depends on the key but not on the plaintext block.

Crucially, `L` does not depend on `K`. The key and round constants affect only the affine offset `B_K`.

The file's `encrypt_ecb` routine also shows that the mode is **ECB with PKCS#7 padding**. It is not AES-GCM, and there is no authentication tag to validate. The challenge's `encrypt_block` routine is the 16-byte block operation we use to construct `L`.

## 3. Recovering the linear transformation

We can obtain `L` without knowing the challenge key. Evaluate the supplied block cipher under an all-zero 128-bit key. For this temporary key:

\[
E_0(P)=L(P)\oplus B_0
\]

and, for the all-zero plaintext block,

\[
E_0(0)=B_0.
\]

XORing these equations cancels the offset:

\[
\boxed{L(P)=E_0(P)\oplus E_0(0)}.
\]

A 128-bit linear transformation is completely determined by its 128 basis-vector outputs. Let \(e_i\) be the 128-bit block with only input bit \(i\) set. Define the matrix columns as:

\[
M_i=L(e_i)=E_0(e_i)\oplus E_0(0),
\qquad 0\leq i<128.
\]

For any block \(P\), its image is then the XOR of the columns corresponding to set input bits:

\[
L(P)=\bigoplus_{i:P_i=1} M_i.
\]

The solver constructs the 128-by-128 binary matrix from these columns and uses Gauss-Jordan elimination over `GF(2)` to compute its inverse. The matrix has full rank:

\[
\operatorname{rank}(M)=128.
\]

Therefore `L` is invertible, and given `Y=L(P)` we can recover:

\[
P=L^{-1}(Y).
\]

## 4. Recovering the affine offset from the public memo

For each 16-byte memo block, we know both its plaintext `P_i` and ciphertext `C_i`. Since the same key and block transformation were used for the memo and vault:

\[
C_i=L(P_i)\oplus B_K.
\]

Rearranging gives:

\[
\boxed{B_K=C_i\oplus L(P_i)}.
\]

The memo is 172 bytes long. The implementation applies PKCS#7 padding, adding four `0x04` bytes, so the padded memo and its ciphertext are both 176 bytes (11 blocks).

We compute the offset independently from all 11 known blocks. Every block produces exactly the same value:

```text
63df9c4dc44ff3348e4a6770d893f89a
```

This agreement across all 11 blocks is an important consistency check: it confirms that the memo ciphertext follows the affine model and that the same block transformation/offset applies throughout.

## 5. Decrypting the vault

For a vault ciphertext block `C_v`, we have:

\[
C_v=L(P_v)\oplus B_K.
\]

First remove the recovered offset:

\[
Y_v=C_v\oplus B_K=L(P_v).
\]

Then apply the inverse linear transformation:

\[
\boxed{P_v=L^{-1}(C_v\oplus B_K)}.
\]

`vault.txt.enc` is 112 bytes, or 7 blocks. Decrypting all seven blocks yields a 112-byte padded plaintext ending in `02 02`. This is valid PKCS#7 padding of length 2, which is removed to obtain the original message.

## 6. Complete solver

Save this as `solve.py` next to the extracted challenge files (`ctaes.py`, `memo.txt`, `memo.txt.enc`, and `vault.txt.enc`). It uses only Python's standard library and the supplied `ctaes.py` implementation.

```python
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
    return [data[i:i + block_size]
            for i in range(0, len(data), block_size)]


# ----------------------------------------------------------------------
# 1. Instantiate the supplied block cipher using a temporary zero key.
#    This is NOT an attempt to guess the real key. It is just a convenient
#    way to evaluate the key-independent linear part of the affine cipher.
# ----------------------------------------------------------------------

zero_round_keys = ctaes.expand_key(bytes(BLOCK_SIZE))


def encrypt_zero_key(block: bytes) -> bytes:
    if len(block) != BLOCK_SIZE:
        raise ValueError("encrypt_block expects exactly 16 bytes")
    return ctaes.encrypt_block(block, zero_round_keys)


zero_block = bytes(BLOCK_SIZE)
E0_zero = encrypt_zero_key(zero_block)


# ----------------------------------------------------------------------
# 2. Build the 128 columns of L.
#
#    L(P) = E_0(P) XOR E_0(0)
#
#    Bit i is represented as bit i of a little-endian 128-bit integer.
#    The same convention is used when converting blocks to/from integers.
# ----------------------------------------------------------------------

columns = []

for input_bit in range(N_BITS):
    basis = bytearray(BLOCK_SIZE)
    basis[input_bit // 8] = 1 << (input_bit % 8)

    image = xor_bytes(
        encrypt_zero_key(bytes(basis)),
        E0_zero,
    )

    columns.append(int.from_bytes(image, "little"))


def apply_linear(block: bytes) -> bytes:
    """Apply L using the precomputed basis-vector columns."""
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


# ----------------------------------------------------------------------
# 3. Convert the column representation to row equations A*x = y,
#    then use Gauss-Jordan elimination over GF(2) on [A | I].
#    The right half of the reduced matrix is A^(-1).
# ----------------------------------------------------------------------

matrix_rows = []

for output_bit in range(N_BITS):
    row = 0
    for input_bit, column in enumerate(columns):
        if (column >> output_bit) & 1:
            row |= 1 << input_bit
    matrix_rows.append(row)

augmented = [
    matrix_rows[row] | (1 << (N_BITS + row))
    for row in range(N_BITS)
]

rank = 0

for column in range(N_BITS):
    pivot = next(
        (row for row in range(column, N_BITS)
         if (augmented[row] >> column) & 1),
        None,
    )

    if pivot is None:
        continue

    augmented[column], augmented[pivot] = (
        augmented[pivot], augmented[column]
    )

    # Eliminate this column from every other row.
    for row in range(N_BITS):
        if row != column and ((augmented[row] >> column) & 1):
            augmented[row] ^= augmented[column]

    rank += 1

if rank != N_BITS:
    raise RuntimeError(
        f"L is not invertible: matrix rank is {rank}, expected {N_BITS}"
    )

# Check that the left half really is the identity matrix.
for row in range(N_BITS):
    left_half = augmented[row] & MASK_128
    if left_half != (1 << row):
        raise RuntimeError("Gauss-Jordan reduction did not produce identity")

inverse_rows = [augmented[row] >> N_BITS for row in range(N_BITS)]


def parity(value: int) -> int:
    """Return the parity (sum of bits modulo 2) of an integer."""
    return value.bit_count() & 1


def apply_inverse(block: bytes) -> bytes:
    """Apply L^(-1) using the rows of the inverse binary matrix."""
    if len(block) != BLOCK_SIZE:
        raise ValueError("L inverse expects exactly 16 bytes")

    y = int.from_bytes(block, "little")
    x = 0

    for input_bit, inverse_row in enumerate(inverse_rows):
        if parity(inverse_row & y):
            x |= 1 << input_bit

    return x.to_bytes(BLOCK_SIZE, "little")


# Sanity-check the matrix inverse against all 128 basis vectors.
for input_bit in range(N_BITS):
    basis = bytearray(BLOCK_SIZE)
    basis[input_bit // 8] = 1 << (input_bit % 8)
    basis = bytes(basis)
    if apply_inverse(apply_linear(basis)) != basis:
        raise RuntimeError(f"Matrix inverse check failed at bit {input_bit}")

print(f"[+] Linear transformation rank: {rank}/{N_BITS}")


# ----------------------------------------------------------------------
# 4. Use the known public memo to recover B_K.
#
#    The memo plaintext is PKCS#7 padded just as it was before encryption.
#    Every block should yield the same B_K = C XOR L(P).
# ----------------------------------------------------------------------

memo = Path("memo.txt").read_bytes()
memo_ciphertext = Path("memo.txt.enc").read_bytes()
memo_padded = pkcs7_pad(memo)

memo_plain_blocks = split_blocks(memo_padded)
memo_cipher_blocks = split_blocks(memo_ciphertext)

if len(memo_plain_blocks) != len(memo_cipher_blocks):
    raise ValueError("Memo plaintext/ciphertext block counts do not match")

if not memo_cipher_blocks:
    raise ValueError("Memo ciphertext is empty")

offsets = {
    xor_bytes(cipher_block, apply_linear(plain_block))
    for plain_block, cipher_block
    in zip(memo_plain_blocks, memo_cipher_blocks)
}

if len(offsets) != 1:
    raise RuntimeError(
        "Memo blocks did not produce one common affine offset: "
        + ", ".join(value.hex() for value in sorted(offsets))
    )

affine_offset = next(iter(offsets))

print(f"[+] Public memo blocks checked: {len(memo_plain_blocks)}")
print(f"[+] Unique affine offsets: {len(offsets)}")
print(f"[+] Recovered affine offset: {affine_offset.hex()}")


# ----------------------------------------------------------------------
# 5. Remove the affine offset from each vault block and apply L^(-1).
# ----------------------------------------------------------------------

vault_ciphertext = Path("vault.txt.enc").read_bytes()
vault_cipher_blocks = split_blocks(vault_ciphertext)

raw_vault_plaintext = bytearray()

for block_number, cipher_block in enumerate(vault_cipher_blocks):
    linear_output = xor_bytes(cipher_block, affine_offset)
    plain_block = apply_inverse(linear_output)

    # Verify each decrypted block by applying L again.
    if apply_linear(plain_block) != linear_output:
        raise RuntimeError(
            f"Linear inverse verification failed for vault block {block_number}"
        )

    raw_vault_plaintext.extend(plain_block)

plaintext = pkcs7_unpad(bytes(raw_vault_plaintext))

print(f"[+] Vault ciphertext blocks decrypted: {len(vault_cipher_blocks)}")
print("[+] PKCS#7 padding: valid")
print("\n===== Vault plaintext =====")
print(plaintext.decode("utf-8"))
```

Run it from the extracted challenge directory:

```bash
python3 solve.py
```

## 7. Recovered output

The solver produces:

```text
[+] Linear transformation rank: 128/128
[+] Public memo blocks checked: 11
[+] Unique affine offsets: 1
[+] Recovered affine offset: 63df9c4dc44ff3348e4a6770d893f89a
[+] Vault ciphertext blocks decrypted: 7
[+] PKCS#7 padding: valid

===== Vault plaintext =====
PRIVATE // prize vault release code
code: Shaastra{no.inverse.no.nonlinearity.no.secret.a6d3}
do not forward.
```

The matrix inverse is also checked on all 128 basis vectors, and each decrypted vault block is checked by applying `L` again. The public memo independently yields the same affine offset for all 11 blocks. Finally, the decrypted plaintext has valid PKCS#7 padding.

## 8. Final flag

```text
Shaastra{no.inverse.no.nonlinearity.no.secret.a6d3}
```

## 9. Root cause and lesson

The implementation attempted to make AES constant-time by replacing the lookup-table S-box with bit operations. However, it also removed the multiplicative inverse that provides the AES S-box's nonlinearity.

The remaining affine S-box makes the entire fixed-key encryption function affine in the plaintext. A single known-plaintext block reveals the key-dependent affine offset once the public linear transformation is known. Because that linear transformation is invertible, any ciphertext encrypted with the same key can then be decrypted directly.

The attack does **not** recover the original AES key. It recovers the plaintext-to-ciphertext linear map from the public implementation, removes the one key-dependent constant using the known memo, and inverts the map.

The central lesson is that constant-time implementation must preserve the cryptographic algorithm. Removing a computationally expensive nonlinear operation from a block cipher does not create a safe optimization; it changes the security properties of the cipher completely.
