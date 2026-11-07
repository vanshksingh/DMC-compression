# DMC Binary File Format Specification (v2.0)

**Project Name:** DMC — Dynamic Multidimensional Compression  
**Magic Identifier:** `b"DMC2"` (`0x44, 0x4D, 0x43, 0x32`)  
**Standard Extension:** `.dmc`  
**Byte Order:** Little-Endian for all multi-byte integers  

---

## 1. Overview and Design Philosophy

The DMC container format is designed for **mathematically exact, zero-loss image representation**. It bridges spectral, spatial, and structural redundancy through dynamic multidimensional transforms.

The format supports:
- Arbitrary image dimensions up to $2^{32}-1 \times 2^{32}-1$.
- 1-channel (Grayscale/Luma), 3-channel (RGB), and 4-channel (RGBA) color representations.
- Modular bit-exact reversible color transforms in the algebraic ring $\mathbb{Z}_{256}$.
- Adaptive dual-mode structural routing:
  - **Pipeline Mode 0 (Global Multidimensional Palette & 2D Index Mapping)**
  - **Pipeline Mode 1 (Continuous-Tone 2D Spatial-Spectral Adaptive Filtering)**

---

## 2. Container Layout

A DMC file consists of a fixed **20-byte Header** followed immediately by the **Compressed Payload**:

```
+-------------------------------------------------------+
|                    DMC File Header                    |
|                       (20 Bytes)                      |
+-------------------------------------------------------+
|                   Compressed Payload                  |
|                   (Variable Length)                   |
+-------------------------------------------------------+
```

---

## 3. Header Specification (20 Bytes)

| Offset (Bytes) | Field Name | Data Type | Description |
|---|---|---|---|
| `0x00 .. 0x03` | `magic` | `[u8; 4]` | Magic identifier: ASCII `DMC2` (`0x44, 0x4D, 0x43, 0x32`). |
| `0x04 .. 0x07` | `width` | `u32` (LE) | Image width in pixels ($W \ge 1$). |
| `0x08 .. 0x0B` | `height` | `u32` (LE) | Image height in pixels ($H \ge 1$). |
| `0x0C` | `channels` | `u8` | Number of image channels: `1` (Gray), `3` (RGB), `4` (RGBA). |
| `0x0D` | `pipeline_mode` | `u8` | Processing pipeline mode: `0 = Palette`, `1 = Continuous2D`. |
| `0x0E` | `submode` | `u8` | Mode parameter: Palette size $K$ (if Mode 0) or Color Transform (if Mode 1). |
| `0x0F` | `entropy_strategy`| `u8` | Entropy model: `0 = Default`, `1 = Filtered`. |
| `0x10 .. 0x13` | `payload_size` | `u32` (LE) | Exact byte length of the compressed payload following the header. |

---

## 4. Pipeline Mode 0: Global Multidimensional Palette

When an image contains $K \le 256$ unique colors (e.g. screenshots, flat graphics, user interfaces, anime artwork, typography, and badges), `pipeline_mode` is set to `0`.

### Submode Byte
The `submode` byte encodes the cardinality $K$:
- Value `1 .. 255`: Exactly $K$ palette entries.
- Value `0`: Exactly $256$ palette entries.

### Payload Structure
```
+-------------------------------------------------------+
| Palette Table: K * channels bytes                     |
| Color 0: [c0, c1, ...], Color 1: [c0, c1, ...], ...   |
+-------------------------------------------------------+
| Compressed 2D Predictive Index Bitstream              |
| (Deflate Level 9 Stream of filtered scanlines)        |
+-------------------------------------------------------+
```

### 2D Index Scanline Filtering
The 2D index array $M(x, y) \in [0, K-1]$ is serialized scanline by scanline ($y = 0 \dots H-1$).
Each scanline begins with a **1-byte Filter Identifier**:
- `0x00 (None)`: $\hat{I} = 0$
- `0x01 (Left)`: $\hat{I} = M(x-1, y)$
- `0x02 (Up)`: $\hat{I} = M(x, y-1)$
- `0x03 (Average)`: $\hat{I} = \lfloor(M(x-1, y) + M(x, y-1)) / 2\rfloor$
- `0x04 (Paeth)`: Standard Paeth linear contour predictor
- `0x05 (MED)`: LOCO-I / Median Edge Detector

For each pixel:
$$\Delta(x, y) = (M(x, y) - \hat{I}(x, y)) \pmod{256}$$

The decoder reverses this deterministically:
$$M(x, y) = (\Delta(x, y) + \hat{I}(x, y)) \pmod{256}$$

---

## 5. Pipeline Mode 1: Continuous-Tone 2D Spatial-Spectral Adaptive

When an image contains complex continuous tones, natural photography, or multi-stop gradients ($K > 256$), `pipeline_mode` is set to `1`.

### Submode Byte (Color Transform Mode)
- `0x00 (None)`: Direct RGB / Grayscale representation.
- `0x01 (GCS)`: Unimodular Green-Centric Subtraction in the algebraic ring $\mathbb{Z}_{256}$:
  - Forward:
    $$R' = (R - G) \pmod{256}$$
    $$G' = G$$
    $$B' = (B - G) \pmod{256}$$
  - Inverse:
    $$R = (R' + G') \pmod{256}$$
    $$G = G'$$
    $$B = (B' + G') \pmod{256}$$

### Interleaved Scanline Filtering
Channels are interleaved at each coordinate:
$$\{ c_0(x, y), c_1(x, y), \dots, c_{C-1}(x, y) \}$$
Each scanline begins with a **1-byte Filter Identifier** ($0..5$).
The filter predictor predicts the same channel from causal neighbors ($W, N, NW$).
The difference byte is:
$$\Delta_c(x, y) = (c(x, y) - \hat{c}(x, y)) \pmod{256}$$

---

## 6. Mathematical Exactness Guarantee

For all valid DMC streams:
$$\text{Decode}(\text{Encode}(I)) \equiv I$$
Exact equality is verified at the raw byte level:
- No quantization.
- No floating-point operations.
- All operations are integer ring morphisms with determinant $\det(J) = 1$.

