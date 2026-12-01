import csv
import tempfile
import time
from pathlib import Path
import quant_forge


def py_sweep(prices, params):
    results = []
    for short_w, long_w in params:
        equity = 1.0
        peak = 1.0
        max_dd = 0.0
        for i in range(long_w, len(prices)):
            short_ma = sum(prices[i - short_w : i]) / short_w
            long_ma = sum(prices[i - long_w : i]) / long_w
            ret = (prices[i] - prices[i - 1]) / prices[i - 1] if prices[i - 1] else 0.0
            pos = 1.0 if short_ma > long_ma else 0.0
            equity *= 1.0 + pos * ret
            if equity > peak:
                peak = equity
            dd = (peak - equity) / peak if peak > 0 else 0.0
            if dd > max_dd:
                max_dd = dd
        results.append((short_w, long_w, equity - 1.0, max_dd))
    return results


def main():
    prices = [100.0 + (i % 50) * 0.25 + i * 0.01 for i in range(2000)]
    params = [(s, l) for s in range(5, 45, 5) for l in range(50, 200, 15)]

    t0 = time.perf_counter()
    py_out = py_sweep(prices, params)
    py_ms = (time.perf_counter() - t0) * 1000

    t0 = time.perf_counter()
    rs_out = quant_forge.sweep_backtests(prices, params)
    rs_ms = (time.perf_counter() - t0) * 1000

    print(f"Backtest sweep ({len(params)} combos x {len(prices)} ticks): Python={py_ms:.1f}ms | Rust={rs_ms:.1f}ms")

    with tempfile.TemporaryDirectory() as tmp:
        csv_path = Path(tmp) / "sample_ticks.csv"
        with csv_path.open("w", newline="", encoding="utf-8") as f:
            w = csv.writer(f)
            w.writerow(["timestamp", "price", "volume"])
            for i in range(50_000):
                w.writerow([1700000000 + i, 100.0 + (i % 20) * 0.1, 2.5])

        t0 = time.perf_counter()
        bars = quant_forge.compress_tick_csv(str(csv_path), 60)
        csv_ms = (time.perf_counter() - t0) * 1000
        print(f"Tick CSV compression (50,000 rows -> {len(bars)} OHLC bars): Rust={csv_ms:.1f}ms")


if __name__ == "__main__":
    main()