# Mathematical Foundations of DMC (Dynamic Multidimensional Compression)

**Author:** Antigravity Compression Research  
**Theoretical Focus:** Information Theory, Reversible Algebraic Transforms, Causal Manifold Prediction, and Entropy Minimization  

---

## 1. Information-Theoretic Problem Formulation

Let an image $I$ be defined as a discrete mapping on a regular 2D lattice $\Omega = \{0, \dots, W-1\} \times \{0, \dots, H-1\}$ into a finite alphabet of channel values:
$$I : \Omega \to \mathcal{A}^C, \quad \mathcal{A} = \{0, 1, \dots, 2^B - 1\}$$
Where $W$ is width, $H$ is height, $C \in \{1, 3, 4\}$ is the channel count, and $B = 8$ is bit depth.

The fundamental objective of lossless compression is to construct an invertible encoding bijection:
$$\mathcal{E} : \mathcal{A}^{W \times H \times C} \to \{0, 1\}^*$$
Such that the expected code length $L(\mathcal{E}(I))$ approaches the joint Shannon entropy:
$$H(I) = -\sum_{i \in \mathcal{A}^{W \times H \times C}} P(i) \log_2 P(i)$$

Because the joint distribution $P(I)$ is intractable due to high-dimensional spatial and spectral dependencies, traditional codecs approximate $H(I)$ through separable models. DMC formulates compression through **Dynamic Multidimensional Embedding (DME)**.

---

## 2. Higher-Dimensional Manifold Embedding (DME)

Rather than treating a pixel solely as $I(x, y, c)$, DMC embeds each pixel into a 5-dimensional causal relationship manifold:
$$\Phi : (x, y, c) \mapsto \left( I(x, y, c), \Delta_h(x, y, c), \Delta_v(x, y, c), \Delta_d(x, y, c), \kappa(x, y, c) \right)$$
Where:
- $\Delta_h = I(x-1, y, c) - I(x-2, y, c)$ (Horizontal gradient momentum)
- $\Delta_v = I(x, y-1, c) - I(x, y-2, c)$ (Vertical gradient momentum)
- $\Delta_d = I(x-1, y-1, c) - I(x, y-1, c)$ (Diagonal curvature)
- $\kappa = |W - NW| + |N - NW|$ (Local spatial activity energy)

Because all coordinates $\{\Delta_h, \Delta_v, \Delta_d, \kappa\}$ are computed strictly from **causal neighbors** $(x' < x \lor y' < y)$, the decoder computes the exact same coordinates without transmitting any side information!

---

## 3. Reversible Unimodular Transforms in the Ring $\mathbb{Z}_{256}^3$

Natural RGB color channels exhibit strong spectral redundancy ($\rho_{RG} \approx 0.96, \rho_{GB} \approx 0.94$). 

### Unimodular Linear Group $SL_3(\mathbb{Z}_{256})$
To guarantee exact losslessness without bit-depth expansion or rounding errors, DMC defines an invertible linear transformation $T$ over the commutative ring $\mathbb{Z}_{256}$:
$$\begin{pmatrix} R' \\ G' \\ B' \end{pmatrix} = T \begin{pmatrix} R \\ G \\ B \end{pmatrix} \pmod{256}$$

The transform $T$ is invertible if and only if $\det(T)$ is a unit in $\mathbb{Z}_{256}$ (i.e., $\gcd(\det(T), 256) = 1$).

DMC employs the **Green-Centric Unimodular Operator (GCS)**:
$$T_{GCS} = \begin{pmatrix} 1 & -1 & 0 \\ 0 & 1 & 0 \\ 0 & -1 & 1 \end{pmatrix}$$

**Theorem 1 (Bijectivity of GCS):**
The transformation $T_{GCS}$ is an automorphism on $\mathbb{Z}_{256}^3$.

*Proof:*
$$\det(T_{GCS}) = 1 \cdot (1 \cdot 1 - 0) - (-1) \cdot (0) + 0 = 1$$
Since $\det(T_{GCS}) = 1$, $\det(T_{GCS})$ is trivially coprime to 256. The inverse matrix is:
$$T_{GCS}^{-1} = \begin{pmatrix} 1 & 1 & 0 \\ 0 & 1 & 0 \\ 0 & 1 & 1 \end{pmatrix}$$
Both $T$ and $T^{-1}$ have strictly integer coefficients. Thus:
$$\forall (R, G, B) \in \mathbb{Z}_{256}^3, \quad T^{-1}(T(R, G, B)) \equiv (R, G, B) \pmod{256}$$
$\blacksquare$

---

## 4. 2D Causal Spatial Prediction Operators

Let the causal neighborhood of coordinate $(x, y)$ be:
$$\begin{array}{ccc}
NW & N & NE \\
W  & (x, y) &
\end{array}$$

DMC formulates six directional predictive models:

### 1. Identity (None)
$$\hat{I}_0(x, y) = 0$$

### 2. Horizontal Left
$$\hat{I}_1(x, y) = W$$

### 3. Vertical Up
$$\hat{I}_2(x, y) = N$$

### 4. Planar Average
$$\hat{I}_3(x, y) = \lfloor (W + N) / 2 \rfloor$$

### 5. Paeth Contour Predictor
Let $p = W + N - NW$.
$$\hat{I}_4(x, y) = \begin{cases}
W & \text{if } |p - W| \le |p - N| \land |p - W| \le |p - NW| \\
N & \text{if } |p - N| \le |p - NW| \\
NW & \text{otherwise}
\end{cases}$$

### 6. Median Edge Detector (MED / LOCO-I)
$$\hat{I}_5(x, y) = \begin{cases}
\min(W, N) & \text{if } NW \ge \max(W, N) \\
\max(W, N) & \text{if } NW \le \min(W, N) \\
W + N - NW & \text{otherwise}
\end{cases}$$

**Geometric Interpretation of MED:**
- If $NW \ge \max(W, N)$, a vertical edge is detected running between $W$ and $(x, y) \implies \hat{I} = \min(W, N)$.
- If $NW \le \min(W, N)$, a horizontal edge is detected running between $N$ and $(x, y) \implies \hat{I} = \max(W, N)$.
- Otherwise, the local surface is a continuous affine plane $I(x, y) \approx W + N - NW$.

---

## 5. Global Structural Dimension: Palette Manifold

For images whose color cardinality $|\mathcal{C}(I)| = K \le 256$, storing 24-bit RGB values directly introduces immense informational redundancy.

DMC projects the 3D RGB manifold onto a discrete 1D indexed manifold:
$$\Psi : \mathcal{C}(I) \to \{0, 1, \dots, K-1\}$$
And constructs the 2D index array $M(x, y) = \Psi(I(x, y))$.

Because graphic elements and UI layouts exhibit spatial continuity in index space, DMC applies 2D spatial prediction directly to the index lattice:
$$\Delta_M(x, y) = (M(x, y) - \hat{M}(x, y)) \pmod{256}$$

### Theorem 2 (Zero-Run Collapse under Index Prediction)
For any uniform polygon $\mathcal{P} \subset \Omega$, $\forall (x, y) \in \text{int}(\mathcal{P})$:
$$\Delta_M(x, y) = (k - k) \pmod{256} = 0$$
Thus, the residual entropy of index space collapses:
$$H(\Delta_M | \text{int}(\mathcal{P})) = 0 \text{ bits/symbol}$$

---

## 6. Rate-Distortion Optimization Formulation

At encode time, DMC solves the discrete optimization problem:
$$m^* = \arg\min_{m \in \mathcal{M}} \mathcal{L}(I, m)$$
Where candidate modes $\mathcal{M}$ include:
$$\mathcal{M} = \{ \text{Palette}, \text{Continuous}_{\text{RGB}}, \text{Continuous}_{\text{GCS}} \}$$
And $\mathcal{L}(I, m)$ is the exact bit cost of the serialized bitstream:
$$\mathcal{L}(I, m) = |H_m| + |\text{Payload}_m|$$

Because $\mathcal{L}(I, m)$ is evaluated exactly rather than estimated via heuristics, DMC is guaranteed to find the global optimum within its hypothesis space.

