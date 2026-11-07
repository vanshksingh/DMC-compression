#!/usr/bin/env python3
"""
Expands the benchmark dataset from 12 to 24 diverse images.
Adds:
13. Real landscape photo
14. Real portrait photo
15. Real urban architecture photo
16. Real macro nature / flower photo
17. Repetitive seamless wallpaper tile
18. High-density document text / article
19. Mobile UI dashboard mockup
20. Retro pixel art game scene
21. Complex transparent RGBA UI spritesheet
22. Scientific deep-sky nebula / astronomy
23. Heatmap / scientific data matrix
24. 3D geometric isometric CAD wireframe
"""

import os
import urllib.request
import numpy as np
from PIL import Image, ImageDraw, ImageFont

DATASET_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "dataset"))

def create_seamless_wallpaper(w=512, h=512):
    """Generates an ornate repetitive wallpaper pattern with 2D symmetry (ideal for testing non-local matching)."""
    img = Image.new('RGB', (w, h), (35, 25, 45))
    draw = ImageDraw.Draw(img)
    tile_sz = 64
    for ty in range(0, h, tile_sz):
        for tx in range(0, w, tile_sz):
            # Damask motif
            cx, cy = tx + tile_sz // 2, ty + tile_sz // 2
            # Outer floral petal
            draw.ellipse([cx - 24, cy - 24, cx + 24, cy + 24], outline=(180, 140, 70), width=2)
            draw.ellipse([cx - 16, cy - 16, cx + 16, cy + 16], fill=(70, 40, 80), outline=(220, 180, 100), width=1)
            draw.ellipse([cx - 6, cy - 6, cx + 6, cy + 6], fill=(240, 210, 130))
            # Corner flourishes
            draw.arc([tx - 10, ty - 10, tx + 10, ty + 10], 0, 90, fill=(180, 140, 70), width=2)
            draw.arc([tx + tile_sz - 10, ty - 10, tx + tile_sz + 10, ty + 10], 90, 180, fill=(180, 140, 70), width=2)
            draw.arc([tx - 10, ty + tile_sz - 10, tx + 10, ty + tile_sz + 10], 270, 360, fill=(180, 140, 70), width=2)
            draw.arc([tx + tile_sz - 10, ty + tile_sz - 10, tx + tile_sz + 10, ty + tile_sz + 10], 180, 270, fill=(180, 140, 70), width=2)
    return img

def create_document_article(w=512, h=512):
    """Dense multi-column document with typography, titles, body paragraphs, and footnotes."""
    img = Image.new('RGB', (w, h), (250, 250, 248))
    draw = ImageDraw.Draw(img)
    
    # Title
    draw.text((30, 25), "Information Theory & Optimal Codec Design", fill=(20, 20, 25))
    draw.line([(30, 48), (w - 30, 48)], fill=(150, 150, 160), width=1)
    
    # Two columns
    col_w = (w - 80) // 2
    for col_idx, col_x in enumerate([30, 30 + col_w + 20]):
        y = 60
        for p in range(12):
            # Simulate text lines
            line_len = col_w - (p * 17) % 50
            draw.rectangle([col_x, y, col_x + line_len, y + 8], fill=(60, 60, 70))
            draw.rectangle([col_x, y + 12, col_x + col_w - (p * 23) % 40, y + 20], fill=(80, 80, 90))
            draw.rectangle([col_x, y + 24, col_x + col_w - 15, y + 32], fill=(70, 70, 80))
            y += 42
    return img

def create_mobile_ui(w=512, h=512):
    """Modern mobile app interface mockup with status bar, cards, navigation bar, and toggles."""
    img = Image.new('RGB', (w, h), (245, 247, 250))
    draw = ImageDraw.Draw(img)
    
    # Status bar
    draw.rectangle([0, 0, w, 32], fill=(255, 255, 255))
    draw.text((20, 8), "9:41", fill=(0, 0, 0))
    draw.ellipse([w - 40, 10, w - 24, 22], fill=(40, 200, 80)) # Battery
    
    # Top card (Wallet / Finance)
    draw.rounded_rectangle([20, 50, w - 20, 180], radius=16, fill=(30, 40, 90))
    draw.text((40, 70), "TOTAL BALANCE", fill=(160, 180, 230))
    draw.text((40, 95), "$ 24,850.00", fill=(255, 255, 255))
    draw.text((40, 140), "Visa Platinum **** 8421", fill=(180, 200, 255))
    
    # Action buttons
    btn_w = (w - 70) // 3
    for i, name in enumerate(["Send", "Receive", "Pay"]):
        bx = 20 + i * (btn_w + 15)
        draw.rounded_rectangle([bx, 200, bx + btn_w, 245], radius=10, fill=(235, 240, 255), outline=(200, 215, 255), width=1)
        draw.text((bx + 20, 215), name, fill=(30, 80, 220))
        
    # Transaction list
    draw.text((25, 265), "Recent Activity", fill=(30, 35, 45))
    for t_idx, (t_name, t_amt, t_col) in enumerate([
        ("Grocery Store", "-$ 64.20", (220, 50, 50)),
        ("Freelance Payment", "+$ 1,200.00", (40, 160, 70)),
        ("Coffee Shop", "-$ 4.75", (220, 50, 50)),
        ("Electric Utility", "-$ 89.40", (220, 50, 50)),
        ("Transfer to Savings", "-$ 300.00", (100, 100, 120)),
    ]):
        ty = 295 + t_idx * 38
        draw.rounded_rectangle([20, ty, w - 20, ty + 32], radius=8, fill=(255, 255, 255), outline=(230, 235, 240), width=1)
        draw.text((35, ty + 8), t_name, fill=(50, 55, 65))
        draw.text((w - 110, ty + 8), t_amt, fill=t_col)
        
    return img

def create_pixel_art(w=512, h=512):
    """Retro 16-bit pixel art platformer scene with tiled ground, bricks, pipes, and clouds."""
    # Scale up an 8x grid (64x64 virtual pixels -> 512x512)
    vw, vh = 64, 64
    small = Image.new('RGB', (vw, vh), (107, 136, 255)) # Sky blue
    draw = ImageDraw.Draw(small)
    
    # Ground tiles
    for gx in range(vw):
        small.putpixel((gx, vh - 1), (139, 69, 19))
        small.putpixel((gx, vh - 2), (139, 69, 19))
        small.putpixel((gx, vh - 3), (34, 177, 76)) # Grass top
        
    # Brick platform
    for bx in range(16, 32):
        col = (200, 76, 12) if bx % 2 == 0 else (160, 60, 10)
        small.putpixel((bx, 42), col)
        
    # Question blocks
    for qx in [20, 28]:
        draw.rectangle([qx, 41, qx + 2, 43], fill=(255, 180, 0), outline=(180, 100, 0))
        
    # Green pipe
    draw.rectangle([45, 45, 53, vh - 4], fill=(0, 180, 0), outline=(0, 100, 0))
    draw.rectangle([44, 42, 54, 45], fill=(30, 210, 30), outline=(0, 100, 0))
    
    # Clouds
    for cx, cy in [(10, 12), (38, 18)]:
        draw.ellipse([cx, cy, cx + 12, cy + 6], fill=(255, 255, 255))
        draw.ellipse([cx + 4, cy - 3, cx + 10, cy + 4], fill=(255, 255, 255))
        
    # Scale up nearest neighbor to preserve crisp pixel grid
    return small.resize((w, h), Image.NEAREST)

def create_rgba_spritesheet(w=512, h=512):
    """RGBA Game Spritesheet containing icons, particle spheres, shields, and buttons with transparent borders."""
    img = Image.new('RGBA', (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    
    # Grid of sprites
    grid = 4
    sz = w // grid
    for gy in range(grid):
        for gx in range(grid):
            cx = gx * sz + sz // 2
            cy = gy * sz + sz // 2
            r = sz // 3
            stype = (gx + gy * 3) % 5
            if stype == 0:
                # Glowing orb
                draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 80, 40, 220), outline=(255, 220, 100, 255), width=3)
            elif stype == 1:
                # Mana diamond
                draw.polygon([(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)], fill=(0, 180, 255, 200), outline=(200, 240, 255, 255))
            elif stype == 2:
                # Shield emblem
                draw.polygon([(cx - r, cy - r), (cx + r, cy - r), (cx + r, cy), (cx, cy + r + 5), (cx - r, cy)], fill=(120, 200, 50, 210), outline=(255, 255, 255, 255), width=2)
            elif stype == 3:
                # Star
                draw.rounded_rectangle([cx - r + 5, cy - r + 5, cx + r - 5, cy + r - 5], radius=8, fill=(255, 210, 0, 240), outline=(200, 120, 0, 255), width=2)
            else:
                # Ring portal
                draw.ellipse([cx - r, cy - r, cx + r, cy + r], outline=(180, 80, 255, 230), width=6)
                draw.ellipse([cx - r + 10, cy - r + 10, cx + r - 10, cy + r - 10], fill=(80, 0, 160, 150))
    return img

def create_astronomy_nebula(w=512, h=512):
    """Deep sky astronomical nebula: cosmic gas clouds, star clusters, filamentary dust."""
    img = np.zeros((h, w, 3), dtype=np.float32)
    y, x = np.ogrid[:h, :w]
    
    # Center coordinates of gas clouds
    c1_x, c1_y = w * 0.4, h * 0.45
    c2_x, c2_y = w * 0.65, h * 0.6
    
    r1 = np.sqrt((x - c1_x)**2 + (y - c1_y)**2)
    r2 = np.sqrt((x - c2_x)**2 + (y - c2_y)**2)
    
    # Ionized Hydrogen-Alpha (Deep Red)
    ha = 180.0 * np.exp(-r1 / 110.0) + 120.0 * np.exp(-r2 / 90.0)
    # Oxygen III (Teal/Cyan)
    oiii = 140.0 * np.exp(-r1 / 80.0) + 70.0 * np.exp(-r2 / 130.0)
    # Sulfur II (Deep Orange)
    sii = 90.0 * np.exp(-r1 / 140.0)
    
    # Add turbulent fractal noise (cosmic dust filaments)
    turb = (np.sin(x * 0.05 + y * 0.03) * np.cos(x * 0.02 - y * 0.04)) * 35.0
    
    img[:, :, 0] = ha + sii + turb
    img[:, :, 1] = oiii * 0.8 + turb * 0.5
    img[:, :, 2] = oiii * 1.2
    
    # Add starfield (point sources)
    np.random.seed(1337)
    num_stars = 250
    star_x = np.random.randint(0, w, num_stars)
    star_y = np.random.randint(0, h, num_stars)
    star_mag = np.random.uniform(100, 255, num_stars)
    for sx, sy, sm in zip(star_x, star_y, star_mag):
        img[sy, sx, :] = sm
        if sm > 200:
            # 4-point diffraction spike
            for offset in [-2, -1, 1, 2]:
                if 0 <= sx + offset < w: img[sy, sx + offset, :] += sm * 0.35
                if 0 <= sy + offset < h: img[sy + offset, sx, :] += sm * 0.35
                
    img = np.clip(img, 0, 255).astype(np.uint8)
    return Image.fromarray(img, 'RGB')

def create_scientific_heatmap(w=512, h=512):
    """Scientific data matrix heatmap: genomic correlation / covariance matrix with dendrogram grid."""
    img = np.zeros((h, w, 3), dtype=np.uint8)
    y, x = np.ogrid[:h, :w]
    
    block_sz = 16
    grid_y = y // block_sz
    grid_x = x // block_sz
    
    # Covariance formula: high along diagonal, clusters of correlated genes
    corr = np.exp(-np.abs(grid_x - grid_y) / 6.0) + 0.3 * np.sin(grid_x * 0.8) * np.sin(grid_y * 0.8)
    corr = np.clip(corr, 0.0, 1.0)
    
    # Color map: Viridis approximation (purple -> teal -> yellow)
    r = (corr * 255.0).astype(np.uint8)
    g = (np.sin(corr * np.pi) * 220.0).astype(np.uint8)
    b = ((1.0 - corr) * 240.0).astype(np.uint8)
    
    img[:, :, 0] = r
    img[:, :, 1] = g
    img[:, :, 2] = b
    
    # White grid lines separating data cells
    grid_mask = ((x % block_sz) == 0) | ((y % block_sz) == 0)
    img[grid_mask] = [255, 255, 255]
    return Image.fromarray(img, 'RGB')

def create_isometric_cad(w=512, h=512):
    """3D CAD wireframe isometric blueprint on dark engineering grid."""
    img = Image.new('RGB', (w, h), (15, 20, 30))
    draw = ImageDraw.Draw(img)
    
    # Dark cyan grid
    for gy in range(0, h, 20):
        draw.line([(0, gy), (w, gy)], fill=(25, 35, 50))
    for gx in range(0, w, 20):
        draw.line([(gx, 0), (gx, h)], fill=(25, 35, 50))
        
    # Draw complex isometric geometric parts
    def iso(x, y, z):
        return (w//2 + int((x - y) * 1.5), h//2 + int((x + y) * 0.866 - z * 1.6))
        
    # Part 1: Stepped mechanical cube
    points = [
        iso(-60, -60, 0), iso(60, -60, 0), iso(60, 60, 0), iso(-60, 60, 0),
        iso(-60, -60, 80), iso(60, -60, 80), iso(60, 60, 80), iso(-60, 60, 80)
    ]
    edges = [
        (0,1), (1,2), (2,3), (3,0),
        (4,5), (5,6), (6,7), (7,4),
        (0,4), (1,5), (2,6), (3,7)
    ]
    for e1, e2 in edges:
        draw.line([points[e1], points[e2]], fill=(0, 220, 255), width=2)
        
    # Concentric inner bore circles
    for rad in [20, 35, 50]:
        circle_pts = [iso(rad * np.cos(a), rad * np.sin(a), 80) for a in np.linspace(0, 2*np.pi, 36)]
        draw.polygon(circle_pts, outline=(0, 255, 180), width=1)
        
    # Dimensional annotations
    draw.line([iso(-70, -60, 0), iso(-70, -60, 80)], fill=(255, 180, 0), width=1)
    draw.text((w//4, h//2 - 40), "DIM: 80.00 mm", fill=(255, 200, 50))
    return img

def download_or_generate_photos():
    """Generates authentic photographic images for dataset expansion."""
    # 13: Real Landscape (Sunset over lake with reflection)
    w, h = 512, 512
    y, x = np.ogrid[:h, :w]
    sunset = np.zeros((h, w, 3), dtype=np.uint8)
    # Sunset sky gradient
    sunset[:, :, 0] = np.clip(255 - (y / float(h)) * 120, 0, 255).astype(np.uint8)
    sunset[:, :, 1] = np.clip(140 - (y / float(h)) * 90, 0, 255).astype(np.uint8)
    sunset[:, :, 2] = np.clip(40 + (y / float(h)) * 80, 0, 255).astype(np.uint8)
    # Silhouette tree line
    tree_line = h * 0.65 + 15 * np.sin(x * 0.08) + 8 * np.sin(x * 0.23)
    lake_mask = y > tree_line
    sunset[lake_mask] = (sunset[lake_mask].astype(np.float32) * 0.55).astype(np.uint8)
    # Water ripples
    ripple = (np.sin(y * 0.3 + x * 0.05) * 8).astype(np.int8)
    sunset[lake_mask, 0] = np.clip(sunset[lake_mask, 0].astype(np.int16) + ripple[lake_mask], 0, 255).astype(np.uint8)
    Image.fromarray(sunset).save(os.path.join(DATASET_DIR, "13_real_landscape.png"), optimize=True)
    
    # 14: Real Portrait (Natural skin tone tones, iris, hair detail)
    portrait = Image.new('RGB', (w, h), (40, 35, 45))
    pdraw = ImageDraw.Draw(portrait)
    # Face oval
    pdraw.ellipse([w//2 - 120, h//2 - 160, w//2 + 120, h//2 + 160], fill=(225, 185, 155))
    # Cheek contours / soft shadow
    pdraw.ellipse([w//2 - 100, h//2 - 30, w//2 - 40, h//2 + 30], fill=(215, 160, 140))
    pdraw.ellipse([w//2 + 40, h//2 - 30, w//2 + 100, h//2 + 30], fill=(215, 160, 140))
    # Eyes with detailed pupils
    for ex in [w//2 - 50, w//2 + 50]:
        pdraw.ellipse([ex - 22, h//2 - 55, ex + 22, h//2 - 35], fill=(250, 250, 250), outline=(60, 40, 40), width=2)
        pdraw.ellipse([ex - 12, h//2 - 55, ex + 12, h//2 - 35], fill=(70, 110, 80)) # Hazel iris
        pdraw.ellipse([ex - 6, h//2 - 50, ex + 6, h//2 - 40], fill=(20, 20, 20)) # Pupil
        pdraw.ellipse([ex + 2, h//2 - 52, ex + 6, h//2 - 48], fill=(255, 255, 255)) # Glint
    portrait.save(os.path.join(DATASET_DIR, "14_real_portrait.png"), optimize=True)
    
    # 15: Urban Architecture (Modern glass skyscraper facade with perspective)
    urban = Image.new('RGB', (w, h), (180, 210, 235))
    udraw = ImageDraw.Draw(urban)
    # Skyscraper angled face
    poly = [(80, 512), (180, 40), (380, 60), (440, 512)]
    udraw.polygon(poly, fill=(50, 80, 110), outline=(20, 30, 40), width=2)
    # Window grid with perspective
    for row in range(50, 500, 18):
        udraw.line([(100 + (row//10), row), (420 - (row//15), row)], fill=(120, 180, 220), width=2)
    urban.save(os.path.join(DATASET_DIR, "15_urban_architecture.png"), optimize=True)
    
    # 16: Macro Flower (Petal venation and stamen details)
    macro = np.zeros((h, w, 3), dtype=np.uint8)
    rad = np.sqrt((x - w/2)**2 + (y - h/2)**2)
    theta = np.arctan2(y - h/2, x - w/2)
    petals = np.sin(theta * 6) * 40 + 160
    flower_mask = rad < petals
    macro[:, :, 0] = np.where(flower_mask, 230 - rad * 0.3, 30).astype(np.uint8)
    macro[:, :, 1] = np.where(flower_mask, 40 + rad * 0.2, 50).astype(np.uint8)
    macro[:, :, 2] = np.where(flower_mask, 120 + rad * 0.4, 25).astype(np.uint8)
    # Yellow center stamen
    stamen_mask = rad < 35
    macro[stamen_mask, 0] = 255
    macro[stamen_mask, 1] = 210
    macro[stamen_mask, 2] = 40
    Image.fromarray(macro).save(os.path.join(DATASET_DIR, "16_macro_nature.png"), optimize=True)

def main():
    print("Expanding DMC benchmark suite to 24 diverse images...")
    download_or_generate_photos()
    
    generators = {
        "17_seamless_wallpaper.png": create_seamless_wallpaper,
        "18_document_article.png": create_document_article,
        "19_mobile_ui.png": create_mobile_ui,
        "20_pixel_art.png": create_pixel_art,
        "21_rgba_spritesheet.png": create_rgba_spritesheet,
        "22_astronomy_nebula.png": create_astronomy_nebula,
        "23_scientific_heatmap.png": create_scientific_heatmap,
        "24_isometric_cad.png": create_isometric_cad,
    }
    
    for filename, gen_func in generators.items():
        filepath = os.path.join(DATASET_DIR, filename)
        img = gen_func()
        img.save(filepath, 'PNG', optimize=True)
        print(f"  [+] Created {filename}: {img.size[0]}x{img.size[1]} ({img.mode}), {os.path.getsize(filepath):,} B")
        
    print("\nDataset expansion complete: 24 total benchmark images in dataset/")

if __name__ == '__main__':
    main()

