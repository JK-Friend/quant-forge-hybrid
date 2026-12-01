# quant_forge

Rust + Python (`PyO3`) engine for fast parameter sweeps, tick CSV OHLC aggregation, and bounded concurrent endpoint checks with safe error handling (`ValueError` / `OSError` instead of panics).

## Highlights
- **Parallel Strategy Sweeps (`Rayon`)**: Evaluates parameter grids across CPU cores (~36x faster than pure Python in benchmark runs).
- **Fast Tick Aggregation**: Compresses tick CSV streams (`timestamp,price,volume`) into `(bucket_ts, open, high, low, close, volume)` bars.
- **Bounded Concurrency & Safe Errors**: Enforces concurrency limits and returns structured errors instead of crashing the Python process.

## Functions
- `sweep_backtests(prices, params)`: Parallel moving-average strategy sweep returning `(short_win, long_win, total_return, max_drawdown)`.
- `compress_tick_csv(path, bucket_seconds)`: Aggregates tick CSV rows (`timestamp,price,volume`) into `(bucket_ts, open, high, low, close, volume)` bars.
- `fetch_endpoints_concurrent(urls, max_concurrent)`: Checks targets in bounded concurrency chunks (`max_concurrent > 0`) and returns status strings per target.

## Run Demo & Tests
```powershell
$env:PYO3_PYTHON = "C:\dev\quant_forge\.venv\bin\python.exe"
$env:PYO3_USE_ABI3_FORWARD_COMPATIBILITY = "1"
.\.venv\bin\python.exe -m maturin develop --release --target x86_64-pc-windows-gnu
.\.venv\bin\python.exe demo.py
.\.venv\bin\python.exe -m pytest -v