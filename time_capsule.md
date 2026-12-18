# Time Capsule

## Challenge summary

Arjun's time-capsule application claims that no password is needed because “the key is the moment you seal it.” The supplied files are:

- `capsule.py` — the program that seals the message.
- `capsule.bin` — the encrypted capsule.
- `note.txt` — a note describing when and where Arjun sealed it.

The objective is to recover the message by reconstructing the key from the sealing timestamp.

## 1. Inspect the source code

The relevant part of `capsule.py` is:

```python
moment = time.time_ns() // 1_000_000
key = hashlib.sha256(str(moment).encode()).digest()[:16]
iv = os.urandom(16)
ct = AES.new(key, AES.MODE_CBC, iv).encrypt(pad(message, 16))
open(out, "wb").write(iv + ct)
```

This reveals the full encryption process:

1. `time.time_ns()` obtains the current time in nanoseconds.
2. Integer division by `1_000_000` converts it to a Unix timestamp in **milliseconds**.
3. The decimal representation of that millisecond timestamp is encoded as bytes.
4. SHA-256 is calculated over those bytes, and the first 16 bytes (128 bits) become the AES key.
5. The message is padded using PKCS#7 to an AES block boundary.
6. AES-CBC encrypts the padded message using a randomly generated 16-byte IV.
7. The file format is `IV || ciphertext`: the first 16 bytes of `capsule.bin` are the IV, and all remaining bytes are the ciphertext.

The IV does not need to be guessed. It is stored at the beginning of the encrypted file. The weak point is that the AES key is derived from a timestamp that is constrained by the note.

## 2. Interpret the desk note

`note.txt` says:

> Sealed the capsule backstage right after the Shaastra closing ceremony - 28 Nov 2026, the clock on my phone said 11:47 PM. Not opening it till 2036! - Arjun, Chennai

The note gives the local date, minute, and location. Chennai uses India Standard Time (IST, UTC+05:30). Since the note gives no seconds or milliseconds, the possible sealing time is any millisecond in this interval:

- Start: `2026-11-28 23:47:00.000 IST`
- End: `2026-11-28 23:47:59.999 IST`

That is exactly **60,000 candidate timestamps**. The source code confirms that testing millisecond timestamps, rather than seconds, is necessary.

## 3. Brute-force the timestamp

For each of the 60,000 candidate millisecond timestamps:

1. Convert the candidate to its decimal string representation.
2. Calculate `SHA256(str(timestamp).encode())[:16]` to derive the AES-128 key.
3. Decrypt the ciphertext with AES-CBC using the IV read from `capsule.bin`.
4. Check whether the decrypted bytes end with valid PKCS#7 padding.
5. For candidates with valid padding, remove the padding and attempt strict UTF-8 decoding. Then check whether the decoded message is readable text.

**Why padding is not enough:** AES-CBC decryption with an incorrect key produces random-looking bytes, and random data can occasionally end in a syntactically valid PKCS#7 padding sequence. In this search, 244 candidates passed the padding check. Only one candidate also decoded as UTF-8 and consisted entirely of printable text (allowing normal line breaks and tabs). Its plaintext contained the expected flag format and a coherent message from Arjun. Thus the result was not selected based on padding alone.

## 4. Reproducible solver

Run the following script from the directory containing `capsule.bin`. It uses the same PyCryptodome library imported by the supplied challenge source (`Crypto.Cipher`). If it is not installed in the local Python environment, install it with `python3 -m pip install pycryptodome`.

```python
from datetime import datetime
from zoneinfo import ZoneInfo
from hashlib import sha256
from pathlib import Path

from Crypto.Cipher import AES

# Read the challenge data. Format: 16-byte IV followed by AES-CBC ciphertext.
data = Path("capsule.bin").read_bytes()
if len(data) < 32:
    raise ValueError("capsule.bin is too short")

iv = data[:16]
ciphertext = data[16:]
if len(ciphertext) % AES.block_size != 0:
    raise ValueError("ciphertext length is not a multiple of the AES block size")

# Arjun's note gives 28 Nov 2026, 11:47 PM in Chennai (IST).
start = datetime(
    2026, 11, 28, 23, 47, 0,
    tzinfo=ZoneInfo("Asia/Kolkata"),
)
start_ms = int(start.timestamp() * 1000)

padding_matches = 0
utf8_matches = 0
readable_matches = []

# Include all 60,000 millisecond values from .000 through .999.
for timestamp_ms in range(start_ms, start_ms + 60_000):
    key = sha256(str(timestamp_ms).encode()).digest()[:16]
    decrypted = AES.new(key, AES.MODE_CBC, iv).decrypt(ciphertext)

    # Validate and remove PKCS#7 padding.
    padding_length = decrypted[-1]
    if not 1 <= padding_length <= AES.block_size:
        continue
    if decrypted[-padding_length:] != bytes([padding_length]) * padding_length:
        continue

    padding_matches += 1
    plaintext = decrypted[:-padding_length]

    # Strict UTF-8 decoding is a stronger filter than padding alone.
    try:
        message = plaintext.decode("utf-8")
    except UnicodeDecodeError:
        continue

    utf8_matches += 1

    # Keep only text that is printable, allowing line breaks and tabs.
    if all(ch.isprintable() or ch in "\r\n\t" for ch in message):
        readable_matches.append((timestamp_ms, message))

print(f"PKCS#7-valid candidates: {padding_matches}")
print(f"UTF-8 candidates: {utf8_matches}")
print(f"Readable candidates: {len(readable_matches)}")

for timestamp_ms, message in readable_matches:
    local_time = datetime.fromtimestamp(
        timestamp_ms / 1000,
        ZoneInfo("Asia/Kolkata"),
    )
    print("Timestamp (Unix ms):", timestamp_ms)
    print("Timestamp (IST):", local_time.isoformat(timespec="milliseconds"))
    print("Recovered message:")
    print(message)
```

## 5. Recovered result

The search produced these results:

| Validation stage | Number of candidates |
|---|---:|
| Timestamp candidates tested | 60,000 |
| Candidates with valid PKCS#7 padding | 244 |
| Candidates that decoded as UTF-8 | 1 |
| Fully printable plaintext candidates | 1 |

The matching timestamp is:

- Local time: **28 November 2026, 23:47:50.721 IST**
- UTC time: **28 November 2026, 18:17:50.721 UTC**
- Unix timestamp in milliseconds: **1795889870721**

The recovered plaintext is:

```text
Dear future me,
if you are reading this, the capsule worked. the code to claim the prize is
Shaastra{time.is.not.a.secret.key.2b9f}
- A
```

## Flag

```text
Shaastra{time.is.not.a.secret.key.2b9f}
```

## Root cause / takeaway

The encryption algorithm itself (AES-128-CBC) was not broken. The weakness was the predictable key derivation: the key was a deterministic hash of the exact sealing time, and the desk note reduced the search space to only 60,000 milliseconds. Hashing a low-entropy, guessable value does not make it secret. The random IV was correctly recoverable from the file and did not prevent the timestamp search.
