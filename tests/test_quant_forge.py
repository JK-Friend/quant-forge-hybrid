import csv
import pytest
import quant_forge


def test_sweep_backtests_valid():
    prices = [100.0 + i * 0.1 for i in range(300)]
    params = [(10, 30), (20, 60)]
    out = quant_forge.sweep_backtests(prices, params)
    assert len(out) == 2
    assert out[0][0] == 10 and out[0][1] == 30


def test_sweep_backtests_rejects_bad_inputs():
    with pytest.raises(ValueError):
        quant_forge.sweep_backtests([100.0, 101.0, 102.0], [(20, 10)])
    with pytest.raises(ValueError):
        quant_forge.sweep_backtests([100.0, float("nan"), 102.0], [(1, 2)])
    with pytest.raises(ValueError):
        quant_forge.sweep_backtests([], [(1, 2)])


def test_compress_tick_csv_bars(tmp_path):
    p = tmp_path / "ticks.csv"
    with p.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["timestamp", "price", "volume"])
        w.writerow([1700000000, 100.0, 5.0])
        w.writerow([1700000010, 105.0, 3.0])
        w.writerow([1700000070, 102.0, 4.0])

    bars = quant_forge.compress_tick_csv(str(p), 60)
    assert len(bars) == 2
    expected_bucket = (1700000000 // 60) * 60
    assert bars[0] == (expected_bucket, 100.0, 105.0, 100.0, 105.0, 8.0)


def test_compress_tick_csv_rejects_bad_inputs(tmp_path):
    with pytest.raises(OSError):
        quant_forge.compress_tick_csv(str(tmp_path / "missing.csv"), 60)
    with pytest.raises(ValueError):
        quant_forge.compress_tick_csv(str(tmp_path / "ticks.csv"), 0)

    bad_row = tmp_path / "bad_row.csv"
    bad_row.write_text("timestamp,price,volume\nnot_a_ts,100.0,1.0\n", encoding="utf-8")
    with pytest.raises(ValueError):
        quant_forge.compress_tick_csv(str(bad_row), 60)


def test_fetch_endpoints_concurrent_rejects_zero_concurrency():
    with pytest.raises(ValueError):
        quant_forge.fetch_endpoints_concurrent(["http://127.0.0.1:9"], 0)


def test_fetch_endpoints_concurrent_handles_unreachable_url():
    out = quant_forge.fetch_endpoints_concurrent(["http://127.0.0.1:9"], 1)
    assert len(out) == 1
    assert out[0].startswith("ERR:")