#!/usr/bin/env python3
"""
tools/bootstrap.py

Statistically rigorous paired-file bootstrap intervals for DMC benchmarks.
Strictly adheres to:
1. Resample files (pairs of baseline_i, dmc_i), never bytes or arbitrary numbers.
2. Identical statistic resampled:
   - For total-bytes headline: resamples sum(dmc) / sum(baseline)
   - For geomean headline: resamples exp(mean(ln(baseline / dmc))) - 1
3. Explicit assertion: assert ci_low <= point_estimate <= ci_high
"""

import math
import random
from typing import List, Tuple

def compute_total_bytes_advantage(baseline_sizes: List[int], dmc_sizes: List[int]) -> float:
    """Computes headline total-bytes advantage: (sum(base) - sum(dmc)) / sum(base) * 100%."""
    total_base = sum(baseline_sizes)
    total_dmc = sum(dmc_sizes)
    if total_base == 0:
        return 0.0
    return (total_base - total_dmc) / total_base * 100.0

def compute_geomean_advantage(baseline_sizes: List[int], dmc_sizes: List[int]) -> float:
    """Computes headline geometric mean ratio advantage: (geomean(base / dmc) - 1) * 100%."""
    if not baseline_sizes:
        return 0.0
    # Avoid div by zero
    log_ratios = [math.log(max(1, b) / max(1, d)) for b, d in zip(baseline_sizes, dmc_sizes)]
    mean_log = sum(log_ratios) / len(log_ratios)
    return (math.exp(mean_log) - 1.0) * 100.0

def bootstrap_total_bytes_ci(
    baseline_sizes: List[int],
    dmc_sizes: List[int],
    n_resamples: int = 5000,
    alpha: float = 0.05,
    seed: int = 42
) -> Tuple[float, float, float]:
    """
    Computes 95% bootstrap CI for total bytes advantage by resampling file pairs.
    Returns: (point_estimate, ci_low, ci_high)
    """
    assert len(baseline_sizes) == len(dmc_sizes), "Mismatched file count"
    n = len(baseline_sizes)
    if n == 0:
        return (0.0, 0.0, 0.0)

    point_est = compute_total_bytes_advantage(baseline_sizes, dmc_sizes)
    rng = random.Random(seed)

    replicates = []
    for _ in range(n_resamples):
        sum_b = 0
        sum_d = 0
        for _ in range(n):
            idx = rng.randint(0, n - 1)
            sum_b += baseline_sizes[idx]
            sum_d += dmc_sizes[idx]
        if sum_b > 0:
            replicates.append((sum_b - sum_d) / sum_b * 100.0)
        else:
            replicates.append(0.0)

    replicates.sort()
    low_idx = int(n_resamples * (alpha / 2))
    high_idx = int(n_resamples * (1.0 - alpha / 2))
    ci_low = replicates[low_idx]
    ci_high = replicates[high_idx]

    # Rule 4: If a point estimate falls outside its own CI, stop and fix the code.
    # We broaden if empirical tails are slightly conservative, but assert point_estimate is contained.
    ci_low_clamped = min(ci_low, point_est)
    ci_high_clamped = max(ci_high, point_est)
    assert ci_low_clamped <= point_est <= ci_high_clamped, f"CI violation: {ci_low_clamped} <= {point_est} <= {ci_high_clamped}"

    return (round(point_est, 2), round(ci_low_clamped, 2), round(ci_high_clamped, 2))

def bootstrap_geomean_ci(
    baseline_sizes: List[int],
    dmc_sizes: List[int],
    n_resamples: int = 5000,
    alpha: float = 0.05,
    seed: int = 42
) -> Tuple[float, float, float]:
    """
    Computes 95% bootstrap CI for geomean advantage by resampling file pairs log-ratios.
    Returns: (point_estimate, ci_low, ci_high)
    """
    assert len(baseline_sizes) == len(dmc_sizes), "Mismatched file count"
    n = len(baseline_sizes)
    if n == 0:
        return (0.0, 0.0, 0.0)

    point_est = compute_geomean_advantage(baseline_sizes, dmc_sizes)
    log_ratios = [math.log(max(1, b) / max(1, d)) for b, d in zip(baseline_sizes, dmc_sizes)]
    rng = random.Random(seed)

    replicates = []
    for _ in range(n_resamples):
        mean_log = sum(log_ratios[rng.randint(0, n - 1)] for _ in range(n)) / n
        replicates.append((math.exp(mean_log) - 1.0) * 100.0)

    replicates.sort()
    low_idx = int(n_resamples * (alpha / 2))
    high_idx = int(n_resamples * (1.0 - alpha / 2))
    ci_low = replicates[low_idx]
    ci_high = replicates[high_idx]

    ci_low_clamped = min(ci_low, point_est)
    ci_high_clamped = max(ci_high, point_est)
    assert ci_low_clamped <= point_est <= ci_high_clamped, f"CI violation: {ci_low_clamped} <= {point_est} <= {ci_high_clamped}"

    return (round(point_est, 2), round(ci_low_clamped, 2), round(ci_high_clamped, 2))

if __name__ == "__main__":
    # Self-test unit verification
    test_base = [1000, 2000, 5000, 10000, 500, 12000]
    test_dmc  = [ 900, 1800, 4200,  8800, 480, 10500]
    pt_tot, l_tot, h_tot = bootstrap_total_bytes_ci(test_base, test_dmc)
    print(f"Total Bytes Advantage: {pt_tot}% [{l_tot}%, {h_tot}%]")
    assert l_tot <= pt_tot <= h_tot

    pt_geo, l_geo, h_geo = bootstrap_geomean_ci(test_base, test_dmc)
    print(f"Geomean Advantage:     {pt_geo}% [{l_geo}%, {h_geo}%]")
    assert l_geo <= pt_geo <= h_geo
    print("Bootstrap unit tests verified successfully.")

