# DMC 6.0 Research Plan (Historical)

> [!NOTE]
> This plan represents historical roadmap planning for DMC 6.0. The active project status, audited frozen benchmark results, and production implementation are documented in [`docs/WIN_REPORT_7.md`](file:///Users/vks/Desktop/Image%20compression%20test/docs/WIN_REPORT_7.md) and [`README.md`](file:///Users/vks/Desktop/Image%20compression%20test/README.md).

## Phase 0 (BLOCKING): PAQ-Class Backend + Unlimited Window

### Current State (DMC 5.0 Weaknesses)
1. `ContextMixer`: 7 simple sub-models, single SSE stage — insufficient context depth
2. 4 MiB chunk hard limit — loses to xz -9e on large-file dictionary matches  
3. Backend uses Range Coder with 8-bit probability precision — loses ~10-15% vs ANS
4. No higher-order context models (order-3..8), no match model, no long-range LZ model

### Phase 0 Target Architecture
1. **PAQ8-class CM backend**: order 1-8 models, bit-history state machine (256 states × 256 contexts), 2-layer neural mixer, SSE with APM cascade, long-range match model (hash chains, 256+ MB lookback)
2. **ANS/rANS for final entropy coding** (replace 8-bit range coder — improves by ~3-5%)
3. **Unlimited window size for max preset** — sliding LZ77/LZMA-class match model
4. **Two-pass encoding**: trial multiple context orders, keep cheapest

### Phase 0 Gate
"transform + DMC 6.0 backend" must beat "transform + xz -9e" in every domain by ≥5%

## Arena Selection (Highest Win Probability First)

### Arena 1: G-code (BEST ODDS — existing strong transform)
- Current: 9.18x vs Brotli-11 10.52x (14.6% deficit) 
- With PAQ backend: expect 12-15x easily
- Key improvements: per-axis order-N CM, field-aware tokenization, arc modeling

### Arena 2: 3D Meshes (GOOD ODDS — existing strong transform)
- Current: 2.59x vs XZ-9e 2.90x (12.2% deficit)
- With PAQ backend: should match or beat xz
- Key: parallelogram prediction, valence coding, float plane CM

### Arena 3: Tabular Data
- Current: 4.29x vs Bzip2 4.57x (6.5% deficit)  
- Key: columnar CM with field-type contexts

### Arena 4: Screenshots/UI Images
- Sub-domain where JXL is weak
- Palette+dict, 2D match models, sprite detection

## Win Criteria (All 6 must pass per arena)
1. ≥10% fewer total bytes than best baseline
2. ≥8% geomean advantage per file  
3. ≥85% individual file wins
4. 95% bootstrap CI excludes zero
5. Bit-exact round-trip, verified on blind set
6. Decode ≥1 MB/s (or labeled archival-only)

