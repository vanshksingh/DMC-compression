# DMC Binary File Format Specification (v4.0)

**Project Name:** DMC — Dynamic Multidimensional Compression  
**Magic Identifier:** `b"DMC4"` (`0x44, 0x4D, 0x43, 0x34`) (Backwards compatible with `DMC3` and `DMC2`)  
**Standard Extension:** `.dmc`  
**Byte Order:** Little-Endian for all multi-byte integers  

---

## 1. Overview and Design Philosophy

The DMC container format is designed for **mathematically exact, zero-loss multi-domain representation**. DMC 4.0 bridges spatial, spectral, non-local, recursive, 3D geometric mesh, and physical CNC/3D-printing toolpath structural redundancy.

The format supports:
- Arbitrary image dimensions up to $2^{32}-1 \times 2^{32}-1$.
- 1-channel (Grayscale/Luma), 3-channel (RGB), and 4-channel (RGBA) color representations.
- Modular bit-exact reversible color transforms in the algebraic ring $\mathbb{Z}_{256}$.
- 3D Mesh formats: Binary STL, ASCII STL, and Stanford PLY with IEEE-754 bit-shuffling and normal vector cross-product synthesis.
- Machine toolpaths: CNC and FDM 3D printing G-code with structural command template deduplication and multi-axis 2nd-order delta modeling.
- Adaptive eight-mode structural routing:
  - **Pipeline Mode 0 (Global Multidimensional Palette & Sub-Byte Bit Packing)**
  - **Pipeline Mode 1 (Continuous-Tone 2D Spatial-Spectral Adaptive Filtering)**
  - **Pipeline Mode 2 (Recursive Residual Adaptive Spatial — RRAS)**
  - **Pipeline Mode 3 (Non-Local Spatial Dictionary — NLSD 2.0)**
  - **Pipeline Mode 4 (Mesh STL — Topological Deduplication & Normal Synthesis)**
  - **Pipeline Mode 5 (Mesh PLY — Header Deduplication & Float Bit-Shuffling)**
  - **Pipeline Mode 6 (G-code — Multi-Axis Continuous Trajectory Delta-of-Delta)**
  - **Pipeline Mode 7 (Planar Spectral — Decoupled Per-Channel 2D Adaptive Filtering)**

---

## 2. Container Layout

A DMC file consists of a fixed **20-byte Header** followed immediately by the **Compressed Payload**:

```text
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
| `0x00 .. 0x03` | `magic` | `[u8; 4]` | Magic identifier: ASCII `DMC4`, `DMC3`, or `DMC2`. |
| `0x04 .. 0x07` | `width` | `u32` (LE) | Image width in pixels, STL triangle count, PLY header length, or G-code line count. |
| `0x08 .. 0x0B` | `height` | `u32` (LE) | Image height in pixels, STL unique vertex count, PLY body length, or G-code template count. |
| `0x0C` | `channels` | `u8` | Number of image channels: `1` (Gray), `3` (RGB), `4` (RGBA), or `0` for mesh/toolpaths. |
| `0x0D` | `pipeline_mode` | `u8` | Processing pipeline mode: `0` to `7`. |
| `0x0E` | `submode` | `u8` | Mode parameter: Palette size $K$, Color Transform, NLSD block size $B$, STL type (`0=Binary`, `1=ASCII`), or PLY format. |
| `0x0F` | `entropy_strategy`| `u8` | Entropy model: `0 = Default`, `1 = Filtered`, `2 = BitPacked`. |
| `0x10 .. 0x13` | `payload_size` | `u32` (LE) | Exact byte length of the compressed payload following the header. |

---

## 4. Pipeline Mode 0: Global Multidimensional Palette & Sub-Byte Bit Packing

When an image contains $K \le 256$ unique colors, `pipeline_mode` is set to `0`.

### Submode Byte
The `submode` byte encodes cardinality $K$:
- Value `1 .. 255`: Exactly $K$ palette entries.
- Value `0`: Exactly $256$ palette entries.

### Entropy Strategy & Sub-Byte Packing
- `entropy_strategy = 0 (Default)`: Raw 8-bit index plane compressed with Deflate / Range Coder.
- `entropy_strategy = 1 (Filtered)`: 2D spatially filtered 8-bit index plane.
- `entropy_strategy = 2 (BitPacked)`: Sub-byte bit packed indices for $K \le 16$:
  - $K \le 2$: 1-bit per pixel (8 indices packed MSB-first per byte).
  - $K \le 4$: 2-bits per pixel (4 indices packed per byte).
  - $K \le 16$: 4-bits per pixel (2 indices packed per byte).

---

## 5. Pipeline Mode 1: Continuous-Tone 2D Spatial-Spectral Adaptive

When an image contains complex continuous tones, natural photography, or multi-stop gradients, `pipeline_mode` is set to `1`.

### Submode Byte (Color Transform Mode)
- `0x00 (None)`: Direct RGB / Grayscale representation.
- `0x01 (GCS)`: Unimodular Green-Centric Subtraction in the algebraic ring $\mathbb{Z}_{256}$:
  - Forward: $R' = (R - G) \pmod{256}, \quad G' = G, \quad B' = (B - G) \pmod{256}$
  - Inverse: $R = (R' + G') \pmod{256}, \quad G = G', \quad B = (B' + G') \pmod{256}$

### Row Spatial Predictors
Each row begins with a 1-byte predictor mode:
- `0: None` ($\hat{I} = 0$)
- `1: Sub` ($\hat{I} = W$)
- `2: Up` ($\hat{I} = N$)
- `3: Average` ($\hat{I} = \lfloor (W + N) / 2 \rfloor$)
- `4: Paeth` ($\hat{I} = \text{Paeth}(W, N, NW)$)
- `5: MED` ($\hat{I} = \text{MED}(W, N, NW)$)

---

## 6. Pipeline Mode 2: Recursive Residual Adaptive Spatial (RRAS)

Applies secondary causal differencing to decorrelate oscillatory residuals:
$$R_2(y, x) = (R_1(y, x) - R_1(y, x-1)) \pmod{256}$$
Decoder inverts via exact prefix summation followed by inverse 2D prediction.

---

## 7. Pipeline Mode 3: Non-Local Spatial Dictionary (NLSD 2.0)

Partitions the image into $B \times B$ blocks ($B \in \{8, 16, 32\}$). Novel blocks are stored in a dynamic dictionary $\mathcal{D}$. Repetitive blocks are encoded as compact tokens:
- **Match Tokens:** 1-byte flag + 1-byte/2-byte index into $\mathcal{D}$, including Dihedral $D_4$ symmetry flags (identity, horizontal flip, vertical flip).
- **Novel Blocks:** Emitted with raw pixel bytes and registered dynamically into $\mathcal{D}$.

---

## 8. Pipeline Mode 4: 3D Mesh STL Compression

Designed for 3D CAD, manufacturing models, and 3D printing STL files.
- **Binary STL (`submode = 0`):**
  - **Vertex Deduplication:** Exploits the 6x duplication factor in triangular meshes ($V_{dupl} \approx 6F$). Extracts unique coordinate table $U$ and connectivity index list $C$.
  - **Normal Vector Synthesis:** Surface unit normals are deterministically generated from triangle vertex cross-products:
    $$\vec{n}_{calc} = \frac{(v_1 - v_0) \times (v_2 - v_0)}{\|(v_1 - v_0) \times (v_2 - v_0)\|}$$
  - **Bitwise Normal Residuals:** Actual normals are encoded as bitwise XOR residuals against calculated normals:
    $$R = \text{bits}(\vec{n}_{actual}) \oplus \text{bits}(\vec{n}_{calc})$$
    Matches are bitwise zero, eliminating ~90% of normal storage!
  - **Coordinate Bit-Shuffling:** 32-bit float coordinate deltas are transposed across byte lanes ($B_0, B_1, B_2, B_3$) to maximize run lengths.
  - **Payload Packaging:** 5 sections (Header, Transposed Coordinates, Varint Connectivity, Transposed Normal Residuals, Attributes) compressed with Zstandard Level 19.
- **ASCII STL (`submode = 1`):** Plain text STL representation compressed with Zstandard Level 19.

---

## 9. Pipeline Mode 5: 3D Mesh PLY Compression

Designed for Stanford Polygon File Format (.ply) meshes.
- Splits file into ASCII header and binary/ASCII body.
- Performs IEEE-754 bit-shuffling on floating-point coordinate and attribute tables.
- Preserves exact element counts, property lists, and vertex color attributes.

---

## 10. Pipeline Mode 6: G-code Toolpath Compression

Designed for CNC machining and 3D printing toolpaths (.gcode, .nc, .g).
- **Structural Command Template Deduplication:** Parses commands into reusable templates with axis parameter slots (`G1 X{X} Y{Y} E{E} F{F}`). Retains command prefixes (`G0`, `G00`, `G1`, `M3`, `M08`) verbatim in the template string.
- **Multi-Axis Physical Trajectory Decoupling:** Channels numbers into independent physical streams: $X, Y, Z, E, F$, and other parameters ($I, J, K, S$).
- **2nd-Order Delta-of-Delta Modeling:** Constant-velocity motion and straight toolpaths satisfy $\Delta^2 X = X[t] - 2X[t-1] + X[t-2] = 0$. 2nd-order deltas are computed for $X$ and $Y$; 1st-order deltas for $Z, E, F$.
- **Exact Precision Tracking:** Records decimal digit count $p$ (with $p = 255$ indicating trailing decimal points e.g. `0.`), ensuring 100% byte-for-byte exact text reconstruction.
- **Flags Byte:** Preserves CRLF line endings and trailing newline status.

---

## 11. Pipeline Mode 7: Planar Spectral Adaptive Filtering

Designed for high-resolution photography and multi-spectral imagery.
- Decouples color channels into independent 2D planar arrays ($R, G, B$ or $Y, U, V$).
- Independently selects the optimal 2D spatial predictor (None, Sub, Up, Average, Paeth, MED) per scanline for each channel plane.
- Eliminates cross-channel predictor interference while preserving exact unimodular color decorrelation.
