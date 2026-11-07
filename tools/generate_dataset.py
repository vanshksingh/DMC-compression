#!/usr/bin/env python3
"""
Dataset Generator for DMC Lossless Compression Research & Benchmarking.
Generates images across 10 diverse categories:
1. Photographs (complex natural scenery, continuous tones)
2. Digital illustrations (smooth blends, painted strokes)
3. Anime artwork (flat areas, crisp ink lines, cel shading)
4. Screenshots (sharp UI elements, font rendering, icons)
5. Text-heavy images (rendered typography, high contrast)
6. Gradients (linear, radial, multi-directional color transitions)
7. Flat-colour graphics (geometric shapes, solid patches, icons)
8. Synthetic patterns (chirp frequencies, Moiré, checkerboards)
9. Noisy images (Gaussian noise, sensor grain)
10. High-detail textures (fine fabric weave, wood grain, stone)
"""

import os
import math
import numpy as np
from PIL import Image, ImageDraw, ImageFont

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))
os.makedirs(DATASET_DIR, exist_ok=True)

def generate_photograph(w=512, h=512):
    """Simulates realistic landscape photography: sky gradient, sun glare, mountains, river, foliage."""
    img = np.zeros((h, w, 3), dtype=np.float32)
    y, x = np.ogrid[:h, :w]
    
    # Sky with atmospheric scattering
    sky_r = 135 + 80 * (y / h)
    sky_g = 180 + 50 * (y / h)
    sky_b = 235 + 20 * (y / h)
    img[:, :, 0] = sky_r
    img[:, :, 1] = sky_g
    img[:, :, 2] = sky_b
    
    # Sun glow
    sun_x, sun_y = int(w * 0.75), int(h * 0.25)
    dist_sun = np.sqrt((x - sun_x)**2 + (y - sun_y)**2)
    glow = np.exp(-dist_sun / 60.0) * 120.0
    img[:, :, 0] += glow
    img[:, :, 1] += glow * 0.9
    img[:, :, 2] += glow * 0.6
    
    # Mountains (layered perlin-like octaves)
    for layer, (base_h, freq, amp, color) in enumerate([
        (h * 0.45, 0.015, 60, [70, 85, 110]),
        (h * 0.55, 0.025, 45, [50, 75, 60]),
        (h * 0.65, 0.04, 30, [35, 55, 30])
    ]):
        ridge = base_h + amp * np.sin(x * freq) + (amp * 0.5) * np.sin(x * freq * 2.3 + layer)
        mask = y > ridge
        for c in range(3):
            # Add subtle texture
            tex = np.sin(x * 0.1) * np.cos(y * 0.1) * 8.0
            img[:, :, c] = np.where(mask, color[c] + tex, img[:, :, c])
            
    # Water/River in foreground
    water_y = int(h * 0.78)
    water_mask = y > water_y
    wave = np.sin(x * 0.05 + y * 0.2) * 12.0
    img[:, :, 0] = np.where(water_mask, 30 + wave * 0.5, img[:, :, 0])
    img[:, :, 1] = np.where(water_mask, 70 + wave, img[:, :, 1])
    img[:, :, 2] = np.where(water_mask, 110 + wave * 1.5, img[:, :, 2])
    
    # Add subtle sensor noise (photographic characteristic)
    noise = np.random.normal(0, 2.5, img.shape)
    img = np.clip(img + noise, 0, 255).astype(np.uint8)
    return Image.fromarray(img, 'RGB')

def generate_digital_illustration(w=512, h=512):
    """Digital painting with soft blends, lighting orbs, and stylized painterly curves."""
    img = Image.new('RGB', (w, h), (25, 20, 45))
    draw = ImageDraw.Draw(img)
    
    # Large soft atmospheric background strokes
    for i in range(12):
        cx = (i * 47) % w
        cy = (i * 61) % h
        r = 80 + (i * 13) % 100
        color = ((i * 35) % 200 + 40, (i * 50) % 180 + 30, (i * 70) % 220 + 35)
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=color)
        
    # Apply a digital gaussian blur effect using numpy
    arr = np.array(img, dtype=np.float32)
    from scipy.ndimage import gaussian_filter
    arr = gaussian_filter(arr, sigma=(8.0, 8.0, 0))
    
    # Add sharp stylized character/element foreground
    fg = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8))
    fg_draw = ImageDraw.Draw(fg)
    
    # Golden moon / magic circle
    fg_draw.ellipse([w//2 - 90, h//2 - 90, w//2 + 90, h//2 + 90], outline=(255, 220, 120), width=4)
    fg_draw.ellipse([w//2 - 70, h//2 - 70, w//2 + 70, h//2 + 70], outline=(255, 180, 80), width=2)
    
    # Stylized petals / crystals
    for angle in np.linspace(0, 2*np.pi, 16, endpoint=False):
        px = w//2 + int(120 * np.cos(angle))
        py = h//2 + int(120 * np.sin(angle))
        fg_draw.polygon([
            (px, py),
            (px + int(20 * np.cos(angle + 0.3)), py + int(20 * np.sin(angle + 0.3))),
            (px + int(45 * np.cos(angle)), py + int(45 * np.sin(angle))),
            (px + int(20 * np.cos(angle - 0.3)), py + int(20 * np.sin(angle - 0.3)))
        ], fill=(240, 130, 180), outline=(255, 255, 255))
        
    return fg

def generate_anime_artwork(w=512, h=512):
    """Anime cel-shaded aesthetic: large flat color regions, bold dark lineart, cel highlights."""
    img = Image.new('RGB', (w, h), (230, 240, 255))
    draw = ImageDraw.Draw(img)
    
    # Background graphic shapes
    draw.rectangle([0, 0, w, h//2], fill=(160, 210, 250))
    draw.polygon([(0, h//2), (w, h//3), (w, h), (0, h)], fill=(245, 235, 220))
    
    # Character hair shape (cel shaded)
    hair_base = [(100, 450), (120, 220), (180, 100), (280, 70), (380, 110), (420, 260), (430, 480), (370, 320), (256, 350), (150, 340)]
    draw.polygon(hair_base, fill=(80, 130, 230), outline=(20, 30, 60), width=3)
    
    # Cel shadow layer on hair
    hair_shadow = [(120, 220), (180, 100), (250, 160), (210, 280), (150, 340)]
    draw.polygon(hair_shadow, fill=(50, 90, 180))
    
    # Face skin tone
    face = [(170, 240), (256, 170), (340, 240), (330, 360), (256, 420), (180, 360)]
    draw.polygon(face, fill=(255, 228, 205), outline=(30, 20, 20), width=3)
    
    # Eyes (anime style)
    # Left eye
    draw.ellipse([200, 280, 235, 330], fill=(20, 50, 120), outline=(10, 10, 20), width=3)
    draw.ellipse([205, 285, 220, 305], fill=(255, 255, 255))
    draw.ellipse([215, 310, 228, 325], fill=(80, 170, 255))
    
    # Right eye
    draw.ellipse([275, 280, 310, 330], fill=(20, 50, 120), outline=(10, 10, 20), width=3)
    draw.ellipse([280, 285, 295, 305], fill=(255, 255, 255))
    draw.ellipse([290, 310, 303, 325], fill=(80, 170, 255))
    
    # Mouth & Blush
    draw.line([(246, 375), (266, 375)], fill=(180, 60, 60), width=3)
    draw.ellipse([185, 335, 215, 350], fill=(255, 180, 180))
    draw.ellipse([295, 335, 325, 350], fill=(255, 180, 180))
    
    return img

def generate_screenshot(w=512, h=512):
    """Accurate OS window screenshot with title bar, buttons, menus, sidebar, and content area."""
    img = Image.new('RGB', (w, h), (240, 242, 245))
    draw = ImageDraw.Draw(img)
    
    # Window container
    margin = 20
    x0, y0, x1, y1 = margin, margin, w - margin, h - margin
    draw.rounded_rectangle([x0, y0, x1, y1], radius=10, fill=(255, 255, 255), outline=(180, 185, 195), width=1)
    
    # Title bar
    title_h = 36
    draw.rounded_rectangle([x0, y0, x1, y0 + title_h], radius=10, fill=(235, 237, 240))
    draw.rectangle([x0, y0 + 15, x1, y0 + title_h], fill=(235, 237, 240))
    draw.line([(x0, y0 + title_h), (x1, y0 + title_h)], fill=(205, 210, 218), width=1)
    
    # Traffic light buttons
    draw.ellipse([x0 + 14, y0 + 12, x0 + 26, y0 + 24], fill=(255, 95, 87))
    draw.ellipse([x0 + 34, y0 + 12, x0 + 46, y0 + 24], fill=(254, 188, 46))
    draw.ellipse([x0 + 54, y0 + 12, x0 + 66, y0 + 24], fill=(40, 201, 64))
    
    # Title text placeholder
    draw.text((w//2 - 60, y0 + 10), "System Dashboard v3.2", fill=(60, 64, 75))
    
    # Sidebar
    sidebar_w = 120
    draw.rectangle([x0, y0 + title_h + 1, x0 + sidebar_w, y1], fill=(245, 247, 250))
    draw.line([(x0 + sidebar_w, y0 + title_h + 1), (x0 + sidebar_w, y1)], fill=(215, 220, 228), width=1)
    
    # Sidebar items
    for idx, name in enumerate(["Overview", "Analytics", "Network", "Databases", "Security", "Settings"]):
        sy = y0 + title_h + 20 + idx * 32
        if idx == 1:
            draw.rounded_rectangle([x0 + 8, sy - 4, x0 + sidebar_w - 8, sy + 22], radius=4, fill=(0, 115, 235))
            draw.text((x0 + 18, sy), name, fill=(255, 255, 255))
        else:
            draw.text((x0 + 18, sy), name, fill=(90, 95, 105))
            
    # Main panel: charts and data cards
    cx0 = x0 + sidebar_w + 16
    draw.text((cx0, y0 + title_h + 16), "Cluster Performance Metrics", fill=(30, 35, 45))
    
    # Card 1
    draw.rounded_rectangle([cx0, y0 + title_h + 46, cx0 + 160, y0 + title_h + 120], radius=6, fill=(250, 251, 253), outline=(220, 225, 232), width=1)
    draw.text((cx0 + 12, y0 + title_h + 56), "CPU LOAD", fill=(120, 125, 135))
    draw.text((cx0 + 12, y0 + title_h + 74), "42.8 %", fill=(0, 180, 120))
    
    # Card 2
    draw.rounded_rectangle([cx0 + 172, y0 + title_h + 46, cx0 + 332, y0 + title_h + 120], radius=6, fill=(250, 251, 253), outline=(220, 225, 232), width=1)
    draw.text((cx0 + 184, y0 + title_h + 56), "THROUGHPUT", fill=(120, 125, 135))
    draw.text((cx0 + 184, y0 + title_h + 74), "1.24 GB/s", fill=(0, 115, 235))
    
    # Grid table
    ty = y0 + title_h + 140
    draw.rectangle([cx0, ty, x1 - 16, y1 - 20], fill=(255, 255, 255), outline=(220, 225, 232), width=1)
    draw.rectangle([cx0, ty, x1 - 16, ty + 28], fill=(240, 243, 248))
    draw.text((cx0 + 10, ty + 6), "Node ID        Status       Latency       Errors", fill=(80, 85, 95))
    for r in range(6):
        row_y = ty + 30 + r * 28
        draw.line([(cx0, row_y), (x1 - 16, row_y)], fill=(235, 238, 243), width=1)
        draw.text((cx0 + 10, row_y + 6), f"worker-0{r+1}     ACTIVE       {12 + r*3} ms         0.00%", fill=(50, 55, 65))
        
    return img

def generate_text_heavy(w=512, h=512):
    """High density text document, code editor with syntax highlighting."""
    img = Image.new('RGB', (w, h), (30, 30, 30))
    draw = ImageDraw.Draw(img)
    
    code_lines = [
        ('// Dynamic Multidimensional Compression (DMC)', (106, 153, 85)),
        ('#include <algorithm>', (197, 134, 192)),
        ('#include <vector>', (197, 134, 192)),
        ('#include <cstdint>', (197, 134, 192)),
        ('', (255, 255, 255)),
        ('struct Point4D {', (78, 201, 176)),
        ('    int32_t x, y, z, w;', (156, 220, 254)),
        ('};', (255, 255, 255)),
        ('', (255, 255, 255)),
        ('int64_t compute_residual(const Point4D& p) {', (220, 220, 170)),
        ('    // Reversible integer lifting step', (106, 153, 85)),
        ('    int64_t delta_h = p.x - p.y;', (212, 212, 212)),
        ('    int64_t delta_v = p.z - p.w;', (212, 212, 212)),
        ('    if (std::abs(delta_h) > 16) {', (197, 134, 192)),
        ('        return delta_h ^ (delta_v << 1);', (206, 145, 120)),
        ('    }', (255, 255, 255)),
        ('    return (p.x + p.y + p.z + p.w) >> 2;', (212, 212, 212)),
        ('}', (255, 255, 255)),
        ('', (255, 255, 255)),
        ('void entropy_encode_tensor(const std::vector<int>& data) {', (220, 220, 170)),
        ('    for (size_t i = 0; i < data.size(); ++i) {', (197, 134, 192)),
        ('        push_rans_symbol(data[i]);', (156, 220, 254)),
        ('    }', (255, 255, 255)),
        ('}', (255, 255, 255)),
    ]
    
    # Draw line numbers and code
    y = 20
    for idx, (line, color) in enumerate(code_lines):
        line_num = f"{idx + 1:2d}"
        draw.text((15, y), line_num, fill=(100, 100, 100))
        draw.text((45, y), line, fill=color)
        y += 20
        
    return img

def generate_gradients(w=512, h=512):
    """Complex multi-stop non-linear and radial gradients across 3 channels."""
    img = np.zeros((h, w, 3), dtype=np.uint8)
    y, x = np.ogrid[:h, :w]
    
    # Diagonal non-linear sweep
    diag = (x * 0.7 + y * 0.3) / (0.7 * w + 0.3 * h)
    r = (np.sin(diag * 2 * np.pi) * 0.5 + 0.5) * 255.0
    
    # Radial sweep centered at (0.3 w, 0.7 h)
    rad1 = np.sqrt((x - 0.3 * w)**2 + (y - 0.7 * h)**2) / (0.5 * np.sqrt(w*w + h*h))
    g = (np.cos(rad1 * 3 * np.pi) * 0.5 + 0.5) * 255.0
    
    # Cross hyperbolic sweep
    hyp = (x / float(w)) * (1.0 - y / float(h))
    b = (hyp * 255.0)
    
    img[:, :, 0] = np.clip(r, 0, 255).astype(np.uint8)
    img[:, :, 1] = np.clip(g, 0, 255).astype(np.uint8)
    img[:, :, 2] = np.clip(b, 0, 255).astype(np.uint8)
    return Image.fromarray(img, 'RGB')

def generate_flat_graphics(w=512, h=512):
    """Vector-like geometric flat graphics, palette-dense, sharp edges."""
    img = Image.new('RGB', (w, h), (245, 245, 240))
    draw = ImageDraw.Draw(img)
    
    colors = [
        (230, 57, 70),   # Crimson
        (241, 250, 238), # Off white
        (168, 218, 220), # Light blue
        (69, 123, 157),  # Steel blue
        (29, 53, 87),    # Dark navy
        (255, 183, 3)    # Amber
    ]
    
    # Grid of sharp geometric shapes
    grid_sz = 4
    cell_w, cell_h = w // grid_sz, h // grid_sz
    for gy in range(grid_sz):
        for gx in range(grid_sz):
            cx0, cy0 = gx * cell_w, gy * cell_h
            cx1, cy1 = cx0 + cell_w, cy0 + cell_h
            bg_col = colors[(gx + gy) % len(colors)]
            fg_col = colors[(gx * 2 + gy + 1) % len(colors)]
            draw.rectangle([cx0, cy0, cx1, cy1], fill=bg_col)
            
            shape_type = (gx + gy * 3) % 4
            pad = 16
            if shape_type == 0:
                draw.ellipse([cx0 + pad, cy0 + pad, cx1 - pad, cy1 - pad], fill=fg_col)
            elif shape_type == 1:
                draw.rectangle([cx0 + pad, cy0 + pad, cx1 - pad, cy1 - pad], fill=fg_col)
            elif shape_type == 2:
                draw.polygon([
                    (cx0 + cell_w//2, cy0 + pad),
                    (cx1 - pad, cy1 - pad),
                    (cx0 + pad, cy1 - pad)
                ], fill=fg_col)
            else:
                draw.polygon([
                    (cx0 + cell_w//2, cy0 + pad),
                    (cx1 - pad, cy0 + cell_h//2),
                    (cx0 + cell_w//2, cy1 - pad),
                    (cx0 + pad, cy0 + cell_h//2)
                ], fill=fg_col)
                
    return img

def generate_synthetic_patterns(w=512, h=512):
    """High-frequency sinusoidal chirps, Moiré interference, concentric rings, checkerboards."""
    img = np.zeros((h, w, 3), dtype=np.uint8)
    y, x = np.ogrid[:h, :w]
    
    # Zone 1: Chirp signal (increasing frequency)
    freq = (x / float(w))**2 * 120.0
    chirp = (np.sin(freq * 2 * np.pi) * 127.0 + 128.0)
    
    # Zone 2: Concentric rings
    r = np.sqrt((x - w/2)**2 + (y - h/2)**2)
    rings = (np.sin(r * 0.25) * 127.0 + 128.0)
    
    # Zone 3: Moiré pattern
    moire = (np.sin(x * 0.3) * np.sin(y * 0.3) * 127.0 + 128.0)
    
    img[:, :, 0] = np.clip(chirp, 0, 255).astype(np.uint8)
    img[:, :, 1] = np.clip(rings, 0, 255).astype(np.uint8)
    img[:, :, 2] = np.clip(moire, 0, 255).astype(np.uint8)
    return Image.fromarray(img, 'RGB')

def generate_noisy_image(w=512, h=512):
    """High-entropy sensor noise with subtle spatial correlation (pink/brown noise)."""
    np.random.seed(42)
    # White noise base
    noise = np.random.normal(128, 45, (h, w, 3))
    # Low frequency smooth variation
    y, x = np.ogrid[:h, :w]
    low_freq = 30 * np.sin(x * 0.01) + 30 * np.cos(y * 0.01)
    noise += low_freq[:, :, None]
    
    img = np.clip(noise, 0, 255).astype(np.uint8)
    return Image.fromarray(img, 'RGB')

def generate_high_detail_texture(w=512, h=512):
    """High detail physical texture: interwoven fabric threads and brick masonry."""
    img = np.zeros((h, w, 3), dtype=np.uint8)
    y, x = np.ogrid[:h, :w]
    
    # Warp and weft threads (fine weave)
    thread_x = np.sin(x * (2 * np.pi / 4.0)) * 40.0
    thread_y = np.cos(y * (2 * np.pi / 4.0)) * 40.0
    weave = 120 + thread_x + thread_y
    
    # Macro brick mortar joints
    brick_w, brick_h = 64, 32
    row = (y // brick_h)
    shift = (row % 2) * (brick_w // 2)
    col = ((x + shift) // brick_w)
    
    in_mortar_x = ((x + shift) % brick_w) < 4
    in_mortar_y = (y % brick_h) < 4
    mortar = in_mortar_x | in_mortar_y
    
    r = np.where(mortar, 210, 160 + weave * 0.4)
    g = np.where(mortar, 205, 80 + weave * 0.3)
    b = np.where(mortar, 195, 60 + weave * 0.2)
    
    img[:, :, 0] = np.clip(r, 0, 255).astype(np.uint8)
    img[:, :, 1] = np.clip(g, 0, 255).astype(np.uint8)
    img[:, :, 2] = np.clip(b, 0, 255).astype(np.uint8)
    return Image.fromarray(img, 'RGB')

def main():
    generators = {
        "01_photograph.png": generate_photograph,
        "02_digital_illustration.png": generate_digital_illustration,
        "03_anime_artwork.png": generate_anime_artwork,
        "04_screenshot.png": generate_screenshot,
        "05_text_heavy.png": generate_text_heavy,
        "06_gradients.png": generate_gradients,
        "07_flat_graphics.png": generate_flat_graphics,
        "08_synthetic_patterns.png": generate_synthetic_patterns,
        "09_noisy_image.png": generate_noisy_image,
        "10_high_detail_texture.png": generate_high_detail_texture,
    }
    
    print("Generating comprehensive test dataset across 10 categories...")
    for filename, gen_func in generators.items():
        filepath = os.path.join(DATASET_DIR, filename)
        img = gen_func()
        img.save(filepath, 'PNG', optimize=True)
        print(f"  [+] Generated {filename}: {img.size[0]}x{img.size[1]} ({img.mode}), size: {os.path.getsize(filepath):,} bytes")
        
    print(f"\nAll 10 benchmark images successfully created in {DATASET_DIR}")

if __name__ == '__main__':
    main()

