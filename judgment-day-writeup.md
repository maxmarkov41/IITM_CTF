# OSINT — Judgment Day (Shaastra CTF, 190 pts)

**Flag:** `Shaastra{end.of.the.world.secret}`

## Solution

**1. Extract the resume's text and link annotations.**
`pdftotext` / `pypdf` on `resume-1.pdf` show a fictional engineer, Dave Synthmort, bragging about an internal, NDA'd "Project TECHCOM". The only outbound links are `github.com/Dave-Synthmort` plus his repos `lsm-kv` and `raft-lite`.

**2. Diff the profile against the resume.**
The GitHub profile page lists two repos the resume doesn't mention: **`genesis`** and `scheduler-utils`. The `genesis` README gives it away:

> Formerly **TECHCOM** (internal codename). Renamed before the public README. Mostly.

It also points to `genesis/vault.py` ("Where are the release keys? Sealed").

**3. Recover the decryption key from public context.**
`vault.py`'s `unseal()` documents the key as *"a date, DDMMYYYY. (Same one as always. Yes, I know.)"*, and `config.py` contains `DAY_ZERO = "1997-08-29T02:14:00"` — Judgment Day — which is also the candidate's birth date on the resume (29 Aug 1997). So the key is `29081997`.

**4. Find the sealed blob in the repo's history.**
No sealed blob appears anywhere on `main`. But `git ls-remote origin` exposes an unmerged PR ref: `refs/pull/1/head`. Fetching it (`git fetch origin refs/pull/1/head:pr1`) shows commit `7932ddb "add local dev config"` committed a full `.env` containing

```
TECHCOM_RELEASE_KEY=sealed:1997082902140000d2a6c0de008849eae297b2ef60329a83ba6c300ea10642924b01e9c36f2d7d0376257c897b13a44d203382ae2da68c471d65bdee1e
```

followed by commit `55a22ca "oops"` deleting the file. Deleted from the worktree — never from the PR ref.

**5. Unseal it with the repo's own code.**

```python
from genesis.vault import unseal
unseal(BLOB, "29081997")  # -> 'Shaastra{end.of.the.world.secret}'
```

The truncated HMAC in `unseal()` authenticates the key, so this is verified, not guessed.

**Takeaway:** the resume is only the pointer; the leak lives in a deleted-but-never-gone `.env` on an unmerged PR ref, and the password was recoverable from public context. Scope stayed read-only on the fictional GitHub account throughout.
