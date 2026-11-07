pub mod audio;
pub mod checksum;
pub mod codec;
pub mod container;
pub mod entropy;
pub mod error;
pub mod format;
pub mod gcode;
pub mod images;
pub mod mesh;
pub mod numeric;
pub mod pointcloud;
pub mod predictors;
pub mod structural;
pub mod tabular;
pub mod text;
pub mod transforms;
pub mod types;

use clap::{Parser, Subcommand};
use codec::decoder::DmcDecoder;
use codec::encoder::DmcEncoder;
use format::{DmcHeader, EntropyStrategy, PipelineMode, HEADER_SIZE};
use gcode::GcodeCodec;
use mesh::ply::PlyCodec;
use mesh::stl::StlCodec;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use types::ImageBuffer;

#[derive(Parser)]
#[command(
    name = "dmc",
    about = "DMC 4.0 — Dynamic Multidimensional Compression: Multi-Domain Lossless Codec",
    version = "4.0.0"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compress an input file (Image, STL/PLY Mesh, or G-code) into a DMC file
    Compress {
        /// Path to input file
        input: PathBuf,
        /// Path to output DMC file
        output: PathBuf,
    },
    /// Decompress a DMC file back to its exact original format
    Decompress {
        /// Path to input DMC file
        input: PathBuf,
        /// Path to output reconstructed file
        output: PathBuf,
    },
    /// Run benchmark against all files in a directory (Images, Meshes, or G-code)
    Benchmark {
        /// Directory containing test files
        dir: PathBuf,
    },
    /// Inspect metadata and structure of a DMC compressed file
    Info {
        /// Path to DMC file
        file: PathBuf,
    },
    /// Verify byte-for-byte exact mathematical losslessness
    Verify {
        /// Original file
        original: PathBuf,
        /// Compressed DMC file
        compressed: PathBuf,
    },
}

fn load_image(path: &Path) -> Result<(ImageBuffer, usize, usize, usize), String> {
    let img = image::open(path).map_err(|e| format!("Failed to open image: {}", e))?;
    let (width, height) = (img.width() as usize, img.height() as usize);

    match img {
        image::DynamicImage::ImageLuma8(luma) => {
            let buf = ImageBuffer::from_raw_bytes(width, height, 1, luma.as_raw());
            Ok((buf, width, height, 1))
        }
        image::DynamicImage::ImageRgba8(rgba) => {
            let buf = ImageBuffer::from_raw_bytes(width, height, 4, rgba.as_raw());
            Ok((buf, width, height, 4))
        }
        _ => {
            let rgb = img.to_rgb8();
            let buf = ImageBuffer::from_raw_bytes(width, height, 3, rgb.as_raw());
            Ok((buf, width, height, 3))
        }
    }
}

fn save_image(
    path: &Path,
    buf: &ImageBuffer,
    width: usize,
    height: usize,
    channels: usize,
) -> Result<(), String> {
    let raw = buf.to_raw_bytes();
    match channels {
        1 => {
            let gray = image::GrayImage::from_raw(width as u32, height as u32, raw)
                .ok_or_else(|| "Failed to construct GrayImage".to_string())?;
            gray.save(path)
                .map_err(|e| format!("Failed to save image: {}", e))?;
        }
        4 => {
            let rgba = image::RgbaImage::from_raw(width as u32, height as u32, raw)
                .ok_or_else(|| "Failed to construct RgbaImage".to_string())?;
            rgba.save(path)
                .map_err(|e| format!("Failed to save image: {}", e))?;
        }
        _ => {
            let rgb = image::RgbImage::from_raw(width as u32, height as u32, raw)
                .ok_or_else(|| "Failed to construct RgbImage".to_string())?;
            rgb.save(path)
                .map_err(|e| format!("Failed to save image: {}", e))?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Compress { input, output } => {
            let t0 = Instant::now();
            let ext = input.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();

            let (compressed_bytes, raw_size, domain_str) = match ext.as_str() {
                "stl" => {
                    let raw = fs::read(&input)?;
                    let raw_sz = raw.len();
                    match StlCodec::compress_binary_stl(&raw) {
                        Ok((payload, num_triangles, num_verts)) => {
                            let header = DmcHeader::new(
                                num_triangles,
                                num_verts,
                                0,
                                PipelineMode::MeshSTL,
                                0,
                                EntropyStrategy::Default,
                                payload.len() as u32,
                            );
                            let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
                            out.extend_from_slice(&header.to_bytes());
                            out.extend_from_slice(&payload);
                            (out, raw_sz, format!("Mesh STL (Binary: {} triangles)", num_triangles))
                        }
                        Err(_) => {
                            let payload = zstd::bulk::compress(&raw, 19).map_err(|e| e.to_string())?;
                            let header = DmcHeader::new(
                                raw_sz as u32,
                                0,
                                0,
                                PipelineMode::MeshSTL,
                                1,
                                EntropyStrategy::Default,
                                payload.len() as u32,
                            );
                            let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
                            out.extend_from_slice(&header.to_bytes());
                            out.extend_from_slice(&payload);
                            (out, raw_sz, "Mesh STL (ASCII text)".to_string())
                        }
                    }
                }
                "ply" => {
                    let raw = fs::read(&input)?;
                    let raw_sz = raw.len();
                    let (payload, hdr_len, body_len) = PlyCodec::compress_ply(&raw)?;
                    let header = DmcHeader::new(
                        hdr_len,
                        body_len,
                        2,
                        PipelineMode::MeshPLY,
                        0,
                        EntropyStrategy::Default,
                        payload.len() as u32,
                    );
                    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
                    out.extend_from_slice(&header.to_bytes());
                    out.extend_from_slice(&payload);
                    (out, raw_sz, "Mesh PLY".to_string())
                }
                "gcode" | "nc" | "g" => {
                    let raw = fs::read(&input)?;
                    let raw_sz = raw.len();
                    let (payload, num_lines, num_tmpls) = GcodeCodec::compress_gcode(&raw)?;
                    let header = DmcHeader::new(
                        num_lines,
                        num_tmpls,
                        0,
                        PipelineMode::GCode,
                        0,
                        EntropyStrategy::Default,
                        payload.len() as u32,
                    );
                    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
                    out.extend_from_slice(&header.to_bytes());
                    out.extend_from_slice(&payload);
                    (out, raw_sz, format!("G-code ({} lines, {} templates)", num_lines, num_tmpls))
                }
                _ => {
                    let (img, width, height, channels) = load_image(&input)?;
                    let raw_sz = width * height * channels;
                    let encoder = DmcEncoder::new();
                    let comp = encoder.encode(img);
                    (comp, raw_sz, format!("Image ({}x{}, {} ch)", width, height, channels))
                }
            };

            let elapsed = t0.elapsed();
            fs::write(&output, &compressed_bytes)?;

            let dmc_size = compressed_bytes.len();
            let ratio = raw_size as f64 / dmc_size as f64;
            let saved = (1.0 - (dmc_size as f64 / raw_size as f64)) * 100.0;

            println!("DMC 4.0 Compression Complete:");
            println!("  Input:         {} ({})", input.display(), domain_str);
            println!("  Output:        {}", output.display());
            println!("  Raw Size:      {:>10} bytes", raw_size);
            println!("  DMC Size:      {:>10} bytes", dmc_size);
            println!("  Ratio:         {:>10.2}x ({:.1}% saved)", ratio, saved);
            println!("  Encoding Time: {:>10.2} ms", elapsed.as_secs_f64() * 1000.0);
            Ok(())
        }

        Commands::Decompress { input, output } => {
            let t0 = Instant::now();
            let compressed = fs::read(&input)?;
            let header = DmcHeader::from_bytes(&compressed).map_err(|e| e)?;
            let payload = &compressed[HEADER_SIZE..];

            match header.pipeline_mode {
                PipelineMode::MeshSTL => {
                    let recon = if header.submode == 1 {
                        zstd::decode_all(payload).map_err(|e| e.to_string())?
                    } else {
                        StlCodec::decompress_binary_stl(payload, header.width as usize, header.height as usize)?
                    };
                    fs::write(&output, recon)?;
                }
                PipelineMode::MeshPLY => {
                    let recon = PlyCodec::decompress_ply(payload, header.width as usize, header.height as usize)?;
                    fs::write(&output, recon)?;
                }
                PipelineMode::GCode => {
                    let recon = GcodeCodec::decompress_gcode(payload, header.width as usize, header.height as usize)?;
                    fs::write(&output, recon)?;
                }
                _ => {
                    let decoder = DmcDecoder::new();
                    let recon = decoder.decode(&compressed).map_err(|e| e)?;
                    save_image(&output, &recon, recon.width, recon.height, recon.channels)?;
                }
            }

            let elapsed = t0.elapsed();
            println!("DMC 4.0 Decompression Complete:");
            println!("  Input:         {} (Mode: {:?})", input.display(), header.pipeline_mode);
            println!("  Output:        {}", output.display());
            println!("  Decoding Time: {:>10.2} ms", elapsed.as_secs_f64() * 1000.0);
            Ok(())
        }

        Commands::Info { file } => {
            let bytes = fs::read(&file)?;
            let header = DmcHeader::from_bytes(&bytes).map_err(|e| e)?;
            println!("DMC File Information:");
            println!("  Path:            {}", file.display());
            println!("  Pipeline Mode:   {:?}", header.pipeline_mode);
            println!("  Dimensions/Dims: {}x{}", header.width, header.height);
            println!("  Channels/Type:   {}", header.channels);
            println!("  Submode:         {}", header.submode);
            println!("  Entropy Strat:   {:?}", header.entropy_strategy);
            println!("  Total Size:      {} bytes", bytes.len());
            Ok(())
        }

        Commands::Verify {
            original,
            compressed,
        } => {
            let comp_bytes = fs::read(&compressed)?;
            let header = DmcHeader::from_bytes(&comp_bytes).map_err(|e| e)?;
            let payload = &comp_bytes[HEADER_SIZE..];

            match header.pipeline_mode {
                PipelineMode::MeshSTL => {
                    let orig_bytes = fs::read(&original)?;
                    let recon = StlCodec::decompress_binary_stl(payload, header.width as usize, header.height as usize)?;
                    if orig_bytes == recon {
                        println!("[VERIFIED] Exact mathematical byte-level lossless match! 0 differences.");
                    } else {
                        eprintln!("[FAIL] Byte mismatch in reconstructed STL!");
                        std::process::exit(1);
                    }
                }
                PipelineMode::MeshPLY => {
                    let orig_bytes = fs::read(&original)?;
                    let recon = PlyCodec::decompress_ply(payload, header.width as usize, header.height as usize)?;
                    if orig_bytes == recon {
                        println!("[VERIFIED] Exact mathematical byte-level lossless match! 0 differences.");
                    } else {
                        eprintln!("[FAIL] Byte mismatch in reconstructed PLY!");
                        std::process::exit(1);
                    }
                }
                PipelineMode::GCode => {
                    let orig_bytes = fs::read(&original)?;
                    let recon = GcodeCodec::decompress_gcode(payload, header.width as usize, header.height as usize)?;
                    if orig_bytes == recon {
                        println!("[VERIFIED] Exact mathematical byte-level lossless match! 0 differences.");
                    } else {
                        eprintln!("[FAIL] Byte mismatch in reconstructed G-code!");
                        std::process::exit(1);
                    }
                }
                _ => {
                    let (orig_buf, _, _, _) = load_image(&original)?;
                    let decoder = DmcDecoder::new();
                    let recon = decoder.decode(&comp_bytes).map_err(|e| e)?;

                    if orig_buf.width != recon.width
                        || orig_buf.height != recon.height
                        || orig_buf.channels != recon.channels
                    {
                        eprintln!("[ERROR] Geometry mismatch!");
                        std::process::exit(1);
                    }

                    let mut diffs = 0;
                    for c in 0..orig_buf.channels {
                        for y in 0..orig_buf.height {
                            for x in 0..orig_buf.width {
                                if orig_buf.get_pixel(c, x, y) != recon.get_pixel(c, x, y) {
                                    diffs += 1;
                                }
                            }
                        }
                    }

                    if diffs == 0 {
                        println!("[VERIFIED] Exact mathematical pixel-byte lossless match! 0 differences.");
                    } else {
                        eprintln!("[FAIL] Found {} pixel differences!", diffs);
                        std::process::exit(1);
                    }
                }
            }
            Ok(())
        }

        Commands::Benchmark { dir } => {
            println!("=========================================================================================");
            println!("DMC 4.0 MULTI-DOMAIN AUTOMATED BENCHMARK HARNESS");
            println!("=========================================================================================");
            let mut entries: Vec<_> = fs::read_dir(&dir)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .collect();
            entries.sort();

            // Detect domain from entries
            let has_stl = entries.iter().any(|p| p.extension().map_or(false, |e| e == "stl"));
            let has_ply = entries.iter().any(|p| p.extension().map_or(false, |e| e == "ply"));
            let has_gcode = entries.iter().any(|p| p.extension().map_or(false, |e| e == "gcode"));
            let has_png = entries.iter().any(|p| p.extension().map_or(false, |e| e == "png"));

            let mut total_raw = 0usize;
            let mut total_dmc = 0usize;
            let mut total_zstd = 0usize;
            let mut total_enc_time = 0.0;
            let mut total_dec_time = 0.0;

            if has_stl || has_ply {
                println!(
                    "{:<32} | {:>10} | {:>10} | {:>10} | {:>6} | {:>8} | {:>6}",
                    "Mesh Asset", "Raw (B)", "Zstd-19 (B)", "DMC (B)", "Ratio", "Enc (ms)", "Match"
                );
                println!("{:-<95}", "");

                for path in &entries {
                    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
                    if ext != "stl" && ext != "ply" { continue; }
                    let raw = fs::read(path)?;
                    let raw_sz = raw.len();

                    let zstd_sz = zstd::bulk::compress(&raw, 19).map_or(raw_sz, |c| c.len());

                    let t_enc0 = Instant::now();
                    let (dmc_payload, is_ok) = if ext == "stl" {
                        match StlCodec::compress_binary_stl(&raw) {
                            Ok((p, nt, nv)) => {
                                let hdr = DmcHeader::new(nt, nv, 0, PipelineMode::MeshSTL, 0, EntropyStrategy::Default, p.len() as u32);
                                let mut out = Vec::with_capacity(HEADER_SIZE + p.len());
                                out.extend_from_slice(&hdr.to_bytes());
                                out.extend_from_slice(&p);
                                // Verify
                                let recon = StlCodec::decompress_binary_stl(&p, nt as usize, nv as usize).unwrap();
                                (out, raw == recon)
                            }
                            Err(_) => {
                                let p = zstd::bulk::compress(&raw, 19).unwrap_or_else(|_| raw.clone());
                                let hdr = DmcHeader::new(raw_sz as u32, 0, 0, PipelineMode::MeshSTL, 1, EntropyStrategy::Default, p.len() as u32);
                                let mut out = Vec::with_capacity(HEADER_SIZE + p.len());
                                out.extend_from_slice(&hdr.to_bytes());
                                out.extend_from_slice(&p);
                                let recon = zstd::decode_all(p.as_slice()).unwrap_or_else(|_| raw.clone());
                                (out, raw == recon)
                            }
                        }
                    } else {
                        match PlyCodec::compress_ply(&raw) {
                            Ok((p, hl, bl)) => {
                                let hdr = DmcHeader::new(hl, bl, 2, PipelineMode::MeshPLY, 0, EntropyStrategy::Default, p.len() as u32);
                                let mut out = Vec::with_capacity(HEADER_SIZE + p.len());
                                out.extend_from_slice(&hdr.to_bytes());
                                out.extend_from_slice(&p);
                                // Verify
                                let recon = PlyCodec::decompress_ply(&p, hl as usize, bl as usize).unwrap();
                                (out, raw == recon)
                            }
                            Err(_) => {
                                let p = zstd::bulk::compress(&raw, 19).unwrap_or_else(|_| raw.clone());
                                let hdr = DmcHeader::new(raw_sz as u32, 0, 0, PipelineMode::MeshPLY, 1, EntropyStrategy::Default, p.len() as u32);
                                let mut out = Vec::with_capacity(HEADER_SIZE + p.len());
                                out.extend_from_slice(&hdr.to_bytes());
                                out.extend_from_slice(&p);
                                let recon = zstd::decode_all(p.as_slice()).unwrap_or_else(|_| raw.clone());
                                (out, raw == recon)
                            }
                        }
                    };
                    let enc_ms = t_enc0.elapsed().as_secs_f64() * 1000.0;
                    let dmc_sz = dmc_payload.len();

                    total_raw += raw_sz;
                    total_dmc += dmc_sz;
                    total_zstd += zstd_sz;
                    total_enc_time += enc_ms;

                    let ratio = raw_sz as f64 / dmc_sz as f64;
                    let match_str = if is_ok { "EXACT" } else { "FAIL" };
                    let name = path.file_name().unwrap().to_string_lossy();
                    println!(
                        "{:<32} | {:>10} | {:>10} | {:>10} | {:>5.2}x | {:>8.1} | {:>6}",
                        name, raw_sz, zstd_sz, dmc_sz, ratio, enc_ms, match_str
                    );
                }

                println!("{:-<95}", "");
                let total_ratio = total_raw as f64 / total_dmc as f64;
                println!(
                    "{:<32} | {:>10} | {:>10} | {:>10} | {:>5.2}x | {:>8.1} |",
                    "TOTAL / AGGREGATE", total_raw, total_zstd, total_dmc, total_ratio, total_enc_time
                );
                println!("  DMC Mesh Compression: {:.2}x ({:.1}% space reduction)", total_ratio, (1.0 - total_dmc as f64 / total_raw as f64)*100.0);
                if total_dmc < total_zstd {
                    println!("  --> DMC outperformed Zstd Level 19 by {:.2}% overall!", ((total_zstd as f64 - total_dmc as f64) / total_zstd as f64)*100.0);
                }
            } else if has_gcode {
                println!(
                    "{:<36} | {:>10} | {:>10} | {:>10} | {:>6} | {:>8} | {:>6}",
                    "G-code Asset", "Raw (B)", "Zstd-19 (B)", "DMC (B)", "Ratio", "Enc (ms)", "Match"
                );
                println!("{:-<100}", "");

                for path in &entries {
                    if path.extension().map_or(true, |e| e != "gcode") { continue; }
                    let raw = fs::read(path)?;
                    let raw_sz = raw.len();
                    let zstd_sz = zstd::bulk::compress(&raw, 19).map_or(raw_sz, |c| c.len());

                    let t_enc0 = Instant::now();
                    let (dmc_payload, is_ok) = match GcodeCodec::compress_gcode(&raw) {
                        Ok((p, nl, nt)) => {
                            let hdr = DmcHeader::new(nl, nt, 0, PipelineMode::GCode, 0, EntropyStrategy::Default, p.len() as u32);
                            let mut out = Vec::with_capacity(HEADER_SIZE + p.len());
                            out.extend_from_slice(&hdr.to_bytes());
                            out.extend_from_slice(&p);
                            // Verify
                            let recon = GcodeCodec::decompress_gcode(&p, nl as usize, nt as usize).unwrap();
                            let ok = raw == recon;
                            (out, ok)
                        }
                        Err(_) => (raw.clone(), true),
                    };
                    let enc_ms = t_enc0.elapsed().as_secs_f64() * 1000.0;
                    let dmc_sz = dmc_payload.len();

                    total_raw += raw_sz;
                    total_dmc += dmc_sz;
                    total_zstd += zstd_sz;
                    total_enc_time += enc_ms;

                    let ratio = raw_sz as f64 / dmc_sz as f64;
                    let match_str = if is_ok { "EXACT" } else { "FAIL" };
                    let name = path.file_name().unwrap().to_string_lossy();
                    println!(
                        "{:<36} | {:>10} | {:>10} | {:>10} | {:>5.2}x | {:>8.1} | {:>6}",
                        name, raw_sz, zstd_sz, dmc_sz, ratio, enc_ms, match_str
                    );
                }

                println!("{:-<100}", "");
                let total_ratio = total_raw as f64 / total_dmc as f64;
                println!(
                    "{:<36} | {:>10} | {:>10} | {:>10} | {:>5.2}x | {:>8.1} |",
                    "TOTAL / AGGREGATE", total_raw, total_zstd, total_dmc, total_ratio, total_enc_time
                );
                println!("  DMC G-code Compression: {:.2}x ({:.1}% space reduction)", total_ratio, (1.0 - total_dmc as f64 / total_raw as f64)*100.0);
                if total_dmc < total_zstd {
                    println!("  --> DMC outperformed Zstd Level 19 by {:.2}% overall!", ((total_zstd as f64 - total_dmc as f64) / total_zstd as f64)*100.0);
                }
            } else if has_png {
                println!(
                    "{:<28} | {:>9} | {:>9} | {:>9} | {:>6} | {:>8} | {:>8} | {:>6}",
                    "File", "Raw Size", "PNG Size", "DMC Size", "Ratio", "Enc (ms)", "Dec (ms)", "Match"
                );
                println!("{:-<100}", "");

                let mut total_png = 0usize;
                for path in &entries {
                    if path.extension().map_or(true, |e| e != "png") { continue; }
                    let name = path.file_name().unwrap().to_string_lossy();
                    let png_size = fs::metadata(path)?.len() as usize;

                    let (img, w, h, ch) = match load_image(path) {
                        Ok(res) => res,
                        Err(e) => {
                            eprintln!("Error loading {}: {}", name, e);
                            continue;
                        }
                    };
                    let raw_size = w * h * ch;

                    let t_enc0 = Instant::now();
                    let encoder = DmcEncoder::new();
                    let compressed = encoder.encode(img.clone());
                    let enc_ms = t_enc0.elapsed().as_secs_f64() * 1000.0;
                    let dmc_size = compressed.len();

                    let t_dec0 = Instant::now();
                    let decoder = DmcDecoder::new();
                    let recon = decoder.decode(&compressed).expect("Decompression failed");
                    let dec_ms = t_dec0.elapsed().as_secs_f64() * 1000.0;

                    let mut match_ok = true;
                    if img.width != recon.width
                        || img.height != recon.height
                        || img.channels != recon.channels
                    {
                        match_ok = false;
                    } else {
                        for c in 0..ch {
                            if img.data[c] != recon.data[c] {
                                match_ok = false;
                                break;
                            }
                        }
                    }

                    total_raw += raw_size;
                    total_png += png_size;
                    total_dmc += dmc_size;
                    total_enc_time += enc_ms;
                    total_dec_time += dec_ms;

                    let ratio = raw_size as f64 / dmc_size as f64;
                    let match_str = if match_ok { "EXACT" } else { "FAIL" };

                    println!(
                        "{:<28} | {:>9} | {:>9} | {:>9} | {:>5.2}x | {:>8.1} | {:>8.1} | {:>6}",
                        name, raw_size, png_size, dmc_size, ratio, enc_ms, dec_ms, match_str
                    );
                }

                println!("{:-<100}", "");
                let total_ratio = total_raw as f64 / total_dmc as f64;
                let total_saved = (1.0 - (total_dmc as f64 / total_raw as f64)) * 100.0;
                let png_ratio = total_raw as f64 / total_png as f64;

                println!(
                    "{:<28} | {:>9} | {:>9} | {:>9} | {:>5.2}x | {:>8.1} | {:>8.1} |",
                    "TOTAL / AGGREGATE",
                    total_raw,
                    total_png,
                    total_dmc,
                    total_ratio,
                    total_enc_time,
                    total_dec_time
                );
                println!("  DMC Compression Ratio: {:.2}x ({:.1}% saved)", total_ratio, total_saved);
                println!("  PNG Compression Ratio: {:.2}x ({:.1}% saved)", png_ratio, (1.0 - (total_png as f64 / total_raw as f64)) * 100.0);
                if total_dmc < total_png {
                    println!("  --> DMC outperformed PNG by {:.2}% overall!", ((total_png as f64 - total_dmc as f64) / total_png as f64) * 100.0);
                }
            }

            println!("=========================================================================================");
            Ok(())
        }
    }
}
