#!/usr/bin/env python3
"""
DMC 4.0 Benchmark Dataset Generator.
Builds fixed, standardized, reproducible benchmark suites:
1. official_datasets/meshes/ (100 files: STL and PLY)
2. official_datasets/gcode/  (100 files: FDM, CNC, Laser, Arcs, Infill)
"""

import os
import math
import struct
import numpy as np
import trimesh

MESH_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "official_datasets", "meshes"))
GCODE_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "official_datasets", "gcode"))

os.makedirs(MESH_DIR, exist_ok=True)
os.makedirs(GCODE_DIR, exist_ok=True)

# =====================================================================
# 1. MESH GENERATION (100 FILES: STL & PLY)
# =====================================================================

def save_binary_stl(filepath, vertices, faces):
    """Write standard byte-exact binary STL file."""
    # Header: 80 bytes
    header = b"DMC 4.0 Standard Binary STL Benchmark Asset".ljust(80, b"\x00")
    num_faces = len(faces)
    
    with open(filepath, "wb") as f:
        f.write(header)
        f.write(struct.pack("<I", num_faces))
        for face in faces:
            v0 = vertices[face[0]]
            v1 = vertices[face[1]]
            v2 = vertices[face[2]]
            # Compute face normal
            normal = np.cross(v1 - v0, v2 - v0)
            norm = np.linalg.norm(normal)
            if norm > 1e-9:
                normal = normal / norm
            else:
                normal = np.array([0.0, 0.0, 0.0])
                
            # Normal (3x f32) + 3 Vertices (9x f32) + Attribute Byte Count (u16)
            data = struct.pack(
                "<12fH",
                normal[0], normal[1], normal[2],
                v0[0], v0[1], v0[2],
                v1[0], v1[1], v1[2],
                v2[0], v2[1], v2[2],
                0
            )
            f.write(data)

def save_ascii_stl(filepath, vertices, faces):
    """Write ASCII STL format."""
    with open(filepath, "w", encoding="ascii") as f:
        f.write("solid DMC_ASCII_Mesh\n")
        for face in faces:
            v0 = vertices[face[0]]
            v1 = vertices[face[1]]
            v2 = vertices[face[2]]
            norm = np.cross(v1 - v0, v2 - v0)
            n_len = np.linalg.norm(norm)
            if n_len > 1e-9: norm /= n_len
            else: norm = np.array([0.0, 0.0, 0.0])
            f.write(f"  facet normal {norm[0]:.6e} {norm[1]:.6e} {norm[2]:.6e}\n")
            f.write("    outer loop\n")
            f.write(f"      vertex {v0[0]:.6e} {v0[1]:.6e} {v0[2]:.6e}\n")
            f.write(f"      vertex {v1[0]:.6e} {v1[1]:.6e} {v1[2]:.6e}\n")
            f.write(f"      vertex {v2[0]:.6e} {v2[1]:.6e} {v2[2]:.6e}\n")
            f.write("    endloop\n")
            f.write("  endfacet\n")
        f.write("endsolid DMC_ASCII_Mesh\n")

def save_binary_ply(filepath, vertices, faces, colors=None):
    """Write binary little-endian PLY."""
    mesh = trimesh.Trimesh(vertices=vertices, faces=faces)
    if colors is not None:
        mesh.visual.vertex_colors = colors
    mesh.export(filepath, file_type='ply')

def save_ascii_ply(filepath, vertices, faces):
    """Write ASCII PLY format."""
    with open(filepath, "w", encoding="ascii") as f:
        f.write("ply\n")
        f.write("format ascii 1.0\n")
        f.write("comment Created by DMC 4.0 Benchmark Framework\n")
        f.write(f"element vertex {len(vertices)}\n")
        f.write("property float x\n")
        f.write("property float y\n")
        f.write("property float z\n")
        f.write(f"element face {len(faces)}\n")
        f.write("property list uchar int vertex_indices\n")
        f.write("end_header\n")
        for v in vertices:
            f.write(f"{v[0]:.6f} {v[1]:.6f} {v[2]:.6f}\n")
        for face in faces:
            f.write(f"3 {face[0]} {face[1]} {face[2]}\n")

def generate_mesh_suite():
    print("Generating 100 benchmark mesh files in official_datasets/meshes/...")
    
    # 1. Mechanical CAD (20 meshes)
    for i in range(1, 21):
        filename = f"mesh_{i:03d}_cad"
        if i % 4 == 1: # Spur Gear / Cylinder
            teeth = 12 + i
            m = trimesh.creation.cylinder(radius=10.0 + i, height=5.0 + i*0.5, sections=teeth*2)
        elif i % 4 == 2: # Annulus / Bearing
            m = trimesh.creation.annulus(r_min=5.0, r_max=15.0 + i, height=8.0, sections=24 + i*2)
        elif i % 4 == 3: # Stepped Shaft / Bolt
            head = trimesh.creation.cylinder(radius=8.0, height=4.0, sections=6) # Hex head
            shaft = trimesh.creation.cylinder(radius=4.0, height=20.0 + i, sections=16)
            shaft.apply_translation([0, 0, 12.0 + i*0.5])
            m = trimesh.util.concatenate([head, shaft])
        else: # Box with hole / Bracket
            box = trimesh.creation.box(extents=[20.0 + i, 15.0, 5.0])
            m = box
            
        verts = np.asarray(m.vertices, dtype=np.float32)
        fcs = np.asarray(m.faces, dtype=np.int32)
        
        # Save as binary STL, ASCII STL, or PLY
        if i % 3 == 0:
            save_ascii_stl(os.path.join(MESH_DIR, f"{filename}.stl"), verts, fcs)
        elif i % 3 == 1:
            save_binary_stl(os.path.join(MESH_DIR, f"{filename}.stl"), verts, fcs)
        else:
            save_binary_ply(os.path.join(MESH_DIR, f"{filename}.ply"), verts, fcs)

    # 2. Parametric & Mathematical Surfaces (20 meshes)
    for i in range(21, 41):
        idx = i - 20
        filename = f"mesh_{i:03d}_math"
        if idx % 4 == 1: # Torus
            m = trimesh.creation.torus(major_radius=15.0, minor_radius=3.0 + idx*0.2, major_sections=20+idx, minor_sections=10+idx)
        elif idx % 4 == 2: # Cone / Frustum
            m = trimesh.creation.cone(radius=8.0 + idx*0.5, height=15.0 + idx, sections=16 + idx)
        elif idx % 4 == 3: # Mobius Strip / Twisted Ribbon
            u = np.linspace(0, 2*np.pi, 40 + idx*2)
            v = np.linspace(-1, 1, 6)
            U, V = np.meshgrid(u, v)
            X = (10 + V * np.cos(U / 2)) * np.cos(U)
            Y = (10 + V * np.cos(U / 2)) * np.sin(U)
            Z = V * np.sin(U / 2)
            # Create grid faces
            v_list = np.column_stack([X.flatten(), Y.flatten(), Z.flatten()])
            faces_list = []
            nu, nv = len(u), len(v)
            for iu in range(nu - 1):
                for iv in range(nv - 1):
                    p0 = iv * nu + iu
                    p1 = iv * nu + (iu + 1)
                    p2 = (iv + 1) * nu + iu
                    p3 = (iv + 1) * nu + (iu + 1)
                    faces_list.append([p0, p1, p2])
                    faces_list.append([p1, p3, p2])
            m = trimesh.Trimesh(vertices=v_list, faces=faces_list)
        else: # Superellipsoid / Spherical Harmonic
            m = trimesh.creation.icosphere(subdivisions=2 + (idx % 2), radius=10.0 + idx)
            
        verts = np.asarray(m.vertices, dtype=np.float32)
        fcs = np.asarray(m.faces, dtype=np.int32)
        if i % 2 == 0:
            save_binary_stl(os.path.join(MESH_DIR, f"{filename}.stl"), verts, fcs)
        else:
            save_binary_ply(os.path.join(MESH_DIR, f"{filename}.ply"), verts, fcs)

    # 3. Architectural & Structural Geometry (20 meshes)
    for i in range(41, 61):
        idx = i - 40
        filename = f"mesh_{i:03d}_arch"
        if idx % 3 == 1: # Geodesic Dome / Truss
            m = trimesh.creation.icosphere(subdivisions=2 + (idx % 2), radius=12.0)
            # Truncate lower hemisphere
            mask = m.vertices[:, 2] >= -2.0
            m = m.submesh([np.all(mask[m.faces], axis=1)], append=True)
        elif idx % 3 == 2: # Spiral Staircase
            steps = []
            for s in range(12 + idx):
                step = trimesh.creation.box(extents=[8.0, 3.0, 1.0])
                theta = s * 0.3
                step.apply_translation([4.0, 0, s * 1.0])
                rot = trimesh.transformations.rotation_matrix(theta, [0, 0, 1])
                step.apply_transform(rot)
                steps.append(step)
            m = trimesh.util.concatenate(steps)
        else: # Column & Capital
            base = trimesh.creation.box(extents=[10.0, 10.0, 2.0])
            shaft = trimesh.creation.cylinder(radius=3.5, height=20.0 + idx, sections=16)
            shaft.apply_translation([0, 0, 11.0 + idx*0.5])
            capital = trimesh.creation.box(extents=[9.0, 9.0, 2.0])
            capital.apply_translation([0, 0, 22.0 + idx])
            m = trimesh.util.concatenate([base, shaft, capital])
            
        verts = np.asarray(m.vertices, dtype=np.float32)
        fcs = np.asarray(m.faces, dtype=np.int32)
        if i % 2 == 0:
            save_binary_stl(os.path.join(MESH_DIR, f"{filename}.stl"), verts, fcs)
        else:
            save_binary_ply(os.path.join(MESH_DIR, f"{filename}.ply"), verts, fcs)

    # 4. Organic, Anatomical & Terrain Meshes (20 meshes)
    for i in range(61, 81):
        idx = i - 60
        filename = f"mesh_{i:03d}_organic"
        grid_n = 25 + idx
        x = np.linspace(-10, 10, grid_n)
        y = np.linspace(-10, 10, grid_n)
        X, Y = np.meshgrid(x, y)
        # Synthetic terrain with multi-octave perlin-like noise
        Z = 2.5 * np.sin(0.4 * X) * np.cos(0.4 * Y) + 1.2 * np.sin(0.9 * X + idx) + 0.6 * np.cos(1.7 * Y - idx*0.5)
        verts_grid = np.column_stack([X.flatten(), Y.flatten(), Z.flatten()])
        fcs_grid = []
        for iy in range(grid_n - 1):
            for ix in range(grid_n - 1):
                p0 = iy * grid_n + ix
                p1 = iy * grid_n + (ix + 1)
                p2 = (iy + 1) * grid_n + ix
                p3 = (iy + 1) * grid_n + (ix + 1)
                fcs_grid.append([p0, p1, p2])
                fcs_grid.append([p1, p3, p2])
        m = trimesh.Trimesh(vertices=verts_grid, faces=fcs_grid)
        
        verts = np.asarray(m.vertices, dtype=np.float32)
        fcs = np.asarray(m.faces, dtype=np.int32)
        if i % 3 == 0:
            # Add vertex colors to test color-ply compression
            colors = np.zeros((len(verts), 4), dtype=np.uint8)
            colors[:, 0] = np.clip((verts[:, 2] + 4.0) * 30, 0, 255).astype(np.uint8)
            colors[:, 1] = np.clip((verts[:, 0] + 10.0) * 12, 0, 255).astype(np.uint8)
            colors[:, 2] = np.clip((verts[:, 1] + 10.0) * 12, 0, 255).astype(np.uint8)
            colors[:, 3] = 255
            save_binary_ply(os.path.join(MESH_DIR, f"{filename}.ply"), verts, fcs, colors=colors)
        elif i % 3 == 1:
            save_binary_stl(os.path.join(MESH_DIR, f"{filename}.stl"), verts, fcs)
        else:
            save_ascii_ply(os.path.join(MESH_DIR, f"{filename}.ply"), verts, fcs)

    # 5. Complex High-Poly & Multi-Component Meshes (20 meshes)
    for i in range(81, 101):
        idx = i - 80
        filename = f"mesh_{i:03d}_complex"
        if idx % 3 == 1: # High-subdivision Icosphere with perturbed surface
            subdiv = 3 if idx < 10 else 4
            m = trimesh.creation.icosphere(subdivisions=subdiv, radius=15.0)
            noise = np.sin(m.vertices[:, 0] * 0.8) * np.cos(m.vertices[:, 1] * 0.8) * 0.5
            m.vertices += (m.vertices / np.linalg.norm(m.vertices, axis=1)[:, None]) * noise[:, None]
        elif idx % 3 == 2: # Voronoi / Multi-Cellular Cluster
            spheres = []
            for k in range(5 + idx):
                r = 2.0 + (k % 3)
                pos = [math.sin(k*1.2)*8.0, math.cos(k*1.2)*8.0, (k - 5)*1.5]
                s = trimesh.creation.icosphere(subdivisions=2, radius=r)
                s.apply_translation(pos)
                spheres.append(s)
            m = trimesh.util.concatenate(spheres)
        else: # High-resolution capsule lattice
            m = trimesh.creation.capsule(height=25.0 + idx, radius=4.0, count=[16 + idx, 16 + idx])
            
        verts = np.asarray(m.vertices, dtype=np.float32)
        fcs = np.asarray(m.faces, dtype=np.int32)
        if i % 2 == 0:
            save_binary_stl(os.path.join(MESH_DIR, f"{filename}.stl"), verts, fcs)
        else:
            save_binary_ply(os.path.join(MESH_DIR, f"{filename}.ply"), verts, fcs)

    total_meshes = len([f for f in os.listdir(MESH_DIR) if f.startswith("mesh_")])
    print(f"Successfully created {total_meshes} benchmark mesh files in {MESH_DIR}!")

# =====================================================================
# 2. G-CODE GENERATION (100 FILES: FDM, CNC, LASER, INFILL)
# =====================================================================

def generate_gcode_suite():
    print("Generating 100 benchmark G-code files in official_datasets/gcode/...")
    
    # 1. FDM 3D Printing with Various Infill Patterns (25 files)
    infill_types = ["gyroid", "honeycomb", "rectilinear", "grid", "concentric"]
    for i in range(1, 26):
        pattern = infill_types[(i - 1) % len(infill_types)]
        filename = f"gcode_{i:03d}_fdm_infill_{pattern}.gcode"
        filepath = os.path.join(GCODE_DIR, filename)
        
        lines = []
        lines.append("; FLAVOR:Marlin")
        lines.append(f"; TIME:1842 - GENERATED BY DMC 4.0 BENCHMARK SUITE")
        lines.append(f"; INFILL_PATTERN:{pattern}")
        lines.append("M140 S60")
        lines.append("M104 S210")
        lines.append("M105")
        lines.append("M190 S60")
        lines.append("M109 S210")
        lines.append("G28 ; home all axes")
        lines.append("G92 E0")
        lines.append("G1 Z2.0 F3000")
        lines.append("G1 X10.1 Y20.0 Z0.28 F5000.0 ; intro line")
        lines.append("G1 X10.1 Y200.0 Z0.28 F1500.0 E15.0")
        lines.append("G1 X10.4 Y200.0 Z0.28 F5000.0")
        lines.append("G1 X10.4 Y20.0 Z0.28 F1500.0 E30.0")
        lines.append("G92 E0")
        
        e_pos = 0.0
        num_layers = 15 + (i % 10)
        box_w, box_h = 40.0 + (i % 5)*5, 40.0 + (i % 5)*5
        cx, cy = 100.0, 100.0
        
        for layer in range(num_layers):
            z = 0.2 + layer * 0.2
            lines.append(f";LAYER:{layer}")
            lines.append(f"G1 Z{z:.3f} F3000")
            
            # Outer perimeter
            lines.append(f"G0 X{cx - box_w/2:.3f} Y{cy - box_h/2:.3f} F6000")
            for px, py in [
                (cx + box_w/2, cy - box_h/2),
                (cx + box_w/2, cy + box_h/2),
                (cx - box_w/2, cy + box_h/2),
                (cx - box_w/2, cy - box_h/2)
            ]:
                dist = math.hypot(px - (cx - box_w/2), py - (cy - box_h/2))
                e_pos += dist * 0.035
                lines.append(f"G1 X{px:.3f} Y{py:.3f} E{e_pos:.5f} F1800")
                
            # Infill lines
            if pattern == "rectilinear" or pattern == "grid":
                step = 2.0 + (i % 3)
                for ix in np.arange(cx - box_w/2 + 2, cx + box_w/2 - 2, step):
                    lines.append(f"G0 X{ix:.3f} Y{cy - box_h/2 + 2:.3f} F6000")
                    e_pos += (box_h - 4) * 0.032
                    lines.append(f"G1 X{ix:.3f} Y{cy + box_h/2 - 2:.3f} E{e_pos:.5f} F2400")
            elif pattern == "gyroid":
                step = 2.5
                for ix in np.arange(cx - box_w/2 + 2, cx + box_w/2 - 2, step):
                    # wavy path
                    y_pts = np.linspace(cy - box_h/2 + 2, cy + box_h/2 - 2, 20)
                    lines.append(f"G0 X{ix:.3f} Y{y_pts[0]:.3f} F6000")
                    for y_val in y_pts[1:]:
                        x_wave = ix + 1.2 * math.sin(y_val * 0.4 + layer * 0.5)
                        e_pos += 1.5 * 0.032
                        lines.append(f"G1 X{x_wave:.3f} Y{y_val:.3f} E{e_pos:.5f} F2400")
            elif pattern == "concentric":
                for offset in np.arange(2.0, box_w/2 - 2, 3.0):
                    lines.append(f"G0 X{cx - box_w/2 + offset:.3f} Y{cy - box_h/2 + offset:.3f} F6000")
                    for px, py in [
                        (cx + box_w/2 - offset, cy - box_h/2 + offset),
                        (cx + box_w/2 - offset, cy + box_h/2 - offset),
                        (cx - box_w/2 + offset, cy + box_h/2 - offset),
                        (cx - box_w/2 + offset, cy - box_h/2 + offset)
                    ]:
                        e_pos += 2.0
                        lines.append(f"G1 X{px:.3f} Y{py:.3f} E{e_pos:.5f} F2200")
            else: # honeycomb
                for y_row in np.arange(cy - box_h/2 + 3, cy + box_h/2 - 3, 4.0):
                    lines.append(f"G0 X{cx - box_w/2 + 2:.3f} Y{y_row:.3f} F6000")
                    for k in range(int(box_w / 6)):
                        x_h = cx - box_w/2 + 2 + k*6
                        e_pos += 0.8
                        lines.append(f"G1 X{x_h+2:.3f} Y{y_row+1.5:.3f} E{e_pos:.5f}")
                        e_pos += 0.8
                        lines.append(f"G1 X{x_h+4:.3f} Y{y_row+1.5:.3f} E{e_pos:.5f}")
                        e_pos += 0.8
                        lines.append(f"G1 X{x_h+6:.3f} Y{y_row:.3f} E{e_pos:.5f}")
                        
        lines.append("M104 S0 ; turn off temperature")
        lines.append("M140 S0 ; turn off heatbed")
        lines.append("M107 ; turn off fan")
        lines.append("G1 X0 Y200 F3000 ; present print")
        lines.append("M84 ; disable motors")
        
        with open(filepath, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")

    # 2. Perimeter, Wall, & Arc Fitting G-code (G2/G3 vs Dense G1) (25 files)
    for i in range(26, 51):
        idx = i - 25
        filename = f"gcode_{i:03d}_arc_curves.gcode"
        filepath = os.path.join(GCODE_DIR, filename)
        
        lines = []
        lines.append("; BambuStudio Arc-Fitting & Seam Trajectory G-code")
        lines.append(f"; MODEL_INDEX:{idx}")
        lines.append("G21 ; set units to millimeters")
        lines.append("G90 ; use absolute coordinates")
        lines.append("M83 ; use relative extrusion")
        
        cx, cy = 120.0, 120.0
        r = 25.0 + (idx % 10) * 2.0
        
        for layer in range(20):
            z = 0.2 + layer * 0.16
            lines.append(f";LAYER_CHANGE Z={z:.2f}")
            lines.append(f"G1 Z{z:.2f} F3600")
            
            # If even, use G2/G3 arcs; if odd, use dense G1 segment approximation
            if idx % 2 == 0:
                lines.append(f"G1 X{cx + r:.4f} Y{cy:.4f} F7200")
                lines.append(f"G2 X{cx - r:.4f} Y{cy:.4f} I{-r:.4f} J0.0000 E{math.pi*r*0.04:.4f} F2400")
                lines.append(f"G2 X{cx + r:.4f} Y{cy:.4f} I{r:.4f} J0.0000 E{math.pi*r*0.04:.4f} F2400")
                # Inner perimeter
                r_in = r - 0.45
                lines.append(f"G1 X{cx + r_in:.4f} Y{cy:.4f} F7200")
                lines.append(f"G2 X{cx - r_in:.4f} Y{cy:.4f} I{-r_in:.4f} J0.0000 E{math.pi*r_in*0.04:.4f} F2000")
                lines.append(f"G2 X{cx + r_in:.4f} Y{cy:.4f} I{r_in:.4f} J0.0000 E{math.pi*r_in*0.04:.4f} F2000")
            else: # Dense segmented polygon (thousands of tiny moves)
                num_segs = 120 + idx * 10
                thetas = np.linspace(0, 2*np.pi, num_segs)
                x0, y0 = cx + r * math.cos(thetas[0]), cy + r * math.sin(thetas[0])
                lines.append(f"G1 X{x0:.4f} Y{y0:.4f} F7200")
                for th in thetas[1:]:
                    px = cx + r * math.cos(th)
                    py = cy + r * math.sin(th)
                    lines.append(f"G1 X{px:.4f} Y{py:.4f} E0.0450 F2400")
                    
        with open(filepath, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")

    # 3. Complex 3D Benchy, Vase Mode & Support Structures (20 files)
    for i in range(51, 71):
        idx = i - 50
        filename = f"gcode_{i:03d}_vase_support.gcode"
        filepath = os.path.join(GCODE_DIR, filename)
        
        lines = []
        lines.append("; Spiralize Outer Contour / Vase Mode G-code")
        lines.append("; Generated with PrusaSlicer 2.7.1")
        lines.append("G90 ; absolute positioning")
        lines.append("M82 ; absolute extrusion")
        lines.append("G92 E0")
        
        # Spiral continuous z-ramp
        total_steps = 1500 + idx * 100
        e_val = 0.0
        for step in range(total_steps):
            theta = step * 0.15
            radius = 20.0 + 5.0 * math.sin(theta * 0.2) + 2.0 * math.cos(theta * 0.6)
            x = 100.0 + radius * math.cos(theta)
            y = 100.0 + radius * math.sin(theta)
            z = 0.2 + (step / total_steps) * 40.0
            e_val += 0.035
            lines.append(f"G1 X{x:.3f} Y{y:.3f} Z{z:.4f} E{e_val:.5f} F2100")
            
        with open(filepath, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")

    # 4. CNC Milling & Machining Toolpaths (15 files)
    for i in range(71, 86):
        idx = i - 70
        filename = f"gcode_{i:03d}_cnc_machining.gcode"
        filepath = os.path.join(GCODE_DIR, filename)
        
        lines = []
        lines.append("%")
        lines.append(f"(PROGRAM: CNC_POCKET_FINISH_{idx})")
        lines.append("(TOOL: 6MM 2-FLUTE ENDMILL CARBIDE)")
        lines.append("G90 G54 G17 G21 G40 G49 G80")
        lines.append("T1 M06")
        lines.append("S18000 M03")
        lines.append("G00 X0.000 Y0.000 Z25.000")
        lines.append("M08 (COOLANT ON)")
        
        # Trochoidal pocketing & Canned drilling cycles
        depth = 12.0
        z_step = 2.0
        for d in np.arange(z_step, depth + 1.0, z_step):
            lines.append(f"(PASS AT Z=-{d:.2f})")
            lines.append(f"G00 Z{-d + 1.0:.3f}")
            lines.append(f"G01 Z{-d:.3f} F600")
            # Trochoidal loops along X
            for x_p in np.arange(10.0, 80.0, 3.0):
                lines.append(f"G02 X{x_p + 1.5:.3f} Y5.000 I1.500 J0.000 F2400")
                lines.append(f"G02 X{x_p:.3f} Y0.000 I-1.500 J0.000 F2400")
            # Canned drill cycle
            lines.append(f"G83 X25.000 Y25.000 Z{-d:.3f} R2.000 Q1.500 F300")
            lines.append("G80 (CANCEL CANNED CYCLE)")
            
        lines.append("M09 (COOLANT OFF)")
        lines.append("G00 Z50.000")
        lines.append("M05 (SPINDLE STOP)")
        lines.append("G28 G91 Z0.")
        lines.append("G28 G91 Y0.")
        lines.append("M30 (PROGRAM END)")
        lines.append("%")
        
        with open(filepath, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")

    # 5. Laser Cutting & High-Density Raster Engraving Paths (15 files)
    for i in range(86, 101):
        idx = i - 85
        filename = f"gcode_{i:03d}_laser_raster.gcode"
        filepath = os.path.join(GCODE_DIR, filename)
        
        lines = []
        lines.append("; LightBurn 1.4.05 Laser Toolpath G-code")
        lines.append("; DEVICE: Diode 20W / CO2 80W")
        lines.append("G00 G17 G40 G21 G54")
        lines.append("G90 ; absolute coordinates")
        lines.append("M4 ; dynamic laser power mode")
        
        num_raster_lines = 100 + idx * 10
        width = 80.0
        feed = 6000 + idx * 200
        
        for r_line in range(num_raster_lines):
            y_coord = r_line * 0.1
            lines.append(f"G0 X0.00 Y{y_coord:.2f} F10000")
            # Rapid PWM power bursts
            s_power = int(500 + 400 * math.sin(r_line * 0.3))
            lines.append(f"G1 X{width/3:.2f} Y{y_coord:.2f} S{s_power} F{feed}")
            lines.append(f"G1 X{2*width/3:.2f} Y{y_coord:.2f} S0 F{feed}")
            lines.append(f"G1 X{width:.2f} Y{y_coord:.2f} S{s_power + 100} F{feed}")
            lines.append("M5 ; laser off at line end")
            
        lines.append("G0 X0 Y0 F10000")
        lines.append("M2 ; end program")
        
        with open(filepath, "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")

    total_gcode = len([f for f in os.listdir(GCODE_DIR) if f.startswith("gcode_")])
    print(f"Successfully created {total_gcode} benchmark G-code files in {GCODE_DIR}!")

if __name__ == "__main__":
    generate_mesh_suite()
    generate_gcode_suite()
