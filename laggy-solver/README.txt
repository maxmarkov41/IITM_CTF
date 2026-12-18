cd laggy-solver
pip3 install z3-solver          # if not installed
cargo build --release           # needs Rust (https://rustup.rs)
python3 solve.py http://34.100.195.217:8081
