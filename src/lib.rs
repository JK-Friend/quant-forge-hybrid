use pyo3::exceptions::{PyIOError, PyValueError};
use pyo3::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader};

struct OhlcBar {
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

fn validate_prices(prices: &[f64]) -> PyResult<()> {
    if prices.is_empty() {
        return Err(PyValueError::new_err("prices must not be empty"));
    }
    if prices.iter().any(|p| !p.is_finite()) {
        return Err(PyValueError::new_err("prices must contain only finite numbers"));
    }
    Ok(())
}

fn run_single_backtest(prices: &[f64], short_win: usize, long_win: usize) -> (f64, f64) {
    if prices.len() <= long_win {
        return (0.0, 0.0);
    }

    let mut equity = 1.0_f64;
    let mut peak = 1.0_f64;
    let mut max_dd = 0.0_f64;

    for i in long_win..prices.len() {
        let short_sum: f64 = prices[(i - short_win)..i].iter().sum();
        let long_sum: f64 = prices[(i - long_win)..i].iter().sum();
        let short_ma = short_sum / (short_win as f64);
        let long_ma = long_sum / (long_win as f64);

        let ret = if prices[i - 1] != 0.0 {
            (prices[i] - prices[i - 1]) / prices[i - 1]
        } else {
            0.0
        };

        let position = if short_ma > long_ma { 1.0 } else { 0.0 };
        equity *= 1.0 + position * ret;

        if equity > peak {
            peak = equity;
        }
        if peak > 0.0 {
            let dd = (peak - equity) / peak;
            if dd > max_dd {
                max_dd = dd;
            }
        }
    }

    (equity - 1.0, max_dd)
}

#[pyfunction]
fn sweep_backtests(
    prices: Vec<f64>,
    params: Vec<(usize, usize)>,
) -> PyResult<Vec<(usize, usize, f64, f64)>> {
    validate_prices(&prices)?;

    for &(short_win, long_win) in &params {
        if short_win == 0 || long_win == 0 {
            return Err(PyValueError::new_err("window sizes must be greater than 0"));
        }
        if short_win >= long_win {
            return Err(PyValueError::new_err(
                "short_window must be less than long_window",
            ));
        }
    }

    let out = params
        .par_iter()
        .map(|&(short_win, long_win)| {
            let (total_ret, max_dd) = run_single_backtest(&prices, short_win, long_win);
            (short_win, long_win, total_ret, max_dd)
        })
        .collect();

    Ok(out)
}

#[pyfunction]
fn compress_tick_csv(
    path: String,
    bucket_seconds: i64,
) -> PyResult<Vec<(i64, f64, f64, f64, f64, f64)>> {
    if bucket_seconds <= 0 {
        return Err(PyValueError::new_err(
            "bucket_seconds must be greater than 0",
        ));
    }

    let file = File::open(&path)
        .map_err(|e| PyIOError::new_err(format!("Failed to open tick CSV '{}': {}", path, e)))?;
    let reader = BufReader::new(file);

    let mut bars: BTreeMap<i64, OhlcBar> = BTreeMap::new();

    for (line_idx, line_res) in reader.lines().enumerate() {
        let line = line_res
            .map_err(|e| PyIOError::new_err(format!("Failed reading line {}: {}", line_idx + 1, e)))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if line_idx == 0 && trimmed.to_ascii_lowercase().starts_with("timestamp") {
            continue;
        }

        let parts: Vec<&str> = trimmed.split(',').map(|s| s.trim()).collect();
        if parts.len() < 3 {
            return Err(PyValueError::new_err(format!(
                "Invalid CSV row at line {}: expected timestamp,price,volume",
                line_idx + 1
            )));
        }

        let ts: i64 = parts[0].parse().map_err(|_| {
            PyValueError::new_err(format!("Invalid timestamp '{}' on line {}", parts[0], line_idx + 1))
        })?;
        let price: f64 = parts[1].parse().map_err(|_| {
            PyValueError::new_err(format!("Invalid price '{}' on line {}", parts[1], line_idx + 1))
        })?;
        let volume: f64 = parts[2].parse().map_err(|_| {
            PyValueError::new_err(format!("Invalid volume '{}' on line {}", parts[2], line_idx + 1))
        })?;

        if !price.is_finite() || !volume.is_finite() {
            return Err(PyValueError::new_err(format!(
                "Non-finite price or volume on line {}",
                line_idx + 1
            )));
        }

        let bucket = ts.div_euclid(bucket_seconds) * bucket_seconds;
        bars.entry(bucket)
            .and_modify(|bar| {
                if price > bar.high {
                    bar.high = price;
                }
                if price < bar.low {
                    bar.low = price;
                }
                bar.close = price;
                bar.volume += volume;
            })
            .or_insert(OhlcBar {
                open: price,
                high: price,
                low: price,
                close: price,
                volume,
            });
    }

    Ok(bars
        .into_iter()
        .map(|(ts, b)| (ts, b.open, b.high, b.low, b.close, b.volume))
        .collect())
}

#[pyfunction]
fn fetch_endpoints_concurrent(
    py: Python<'_>,
    urls: Vec<String>,
    max_concurrent: usize,
) -> PyResult<Vec<String>> {
    if max_concurrent == 0 {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
            "max_concurrent must be greater than 0",
        ));
    }

    py.allow_threads(|| {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!(
                    "failed to build tokio runtime: {e}"
                ))
            })?;

        rt.block_on(async {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .map_err(|e| {
                    PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!(
                        "failed to build http client: {e}"
                    ))
                })?;

            let mut results = Vec::with_capacity(urls.len());
            for chunk in urls.chunks(max_concurrent) {
                let mut handles = Vec::with_capacity(chunk.len());
                for url in chunk {
                    let c = client.clone();
                    let u = url.clone();
                    handles.push(tokio::spawn(async move {
                        match c.get(&u).send().await {
                            Ok(resp) => {
                                let status = resp.status();
                                match resp.text().await {
                                    Ok(body) => format!("OK {}: {}", status.as_u16(), body.len()),
                                    Err(e) => format!("ERR: {e}"),
                                }
                            }
                            Err(e) => format!("ERR: {e}"),
                        }
                    }));
                }

                for h in handles {
                    match h.await {
                        Ok(val) => results.push(val),
                        Err(e) => results.push(format!("ERR: {e}")),
                    }
                }
            }
            Ok(results)
        })
    })
}

#[pymodule]
fn quant_forge(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(sweep_backtests, m)?)?;
    m.add_function(wrap_pyfunction!(compress_tick_csv, m)?)?;
    m.add_function(wrap_pyfunction!(fetch_endpoints_concurrent, m)?)?;
    Ok(())
}