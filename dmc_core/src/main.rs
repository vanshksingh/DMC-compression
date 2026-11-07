pub mod codec;
pub mod entropy;
pub mod format;
pub mod predictors;
pub mod structural;
pub mod transforms;
pub mod types;

use clap::{Parser, Subcommand};
use codec::decoder::DmcDecoder;
use codec::encoder::DmcEncoder;
use format::DmcHeader;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use types::ImageBuffer;

#[derive(Parser)]
#[command(
    name = "dmc",
    about = "DMC — Dynamic Multidimensional Compression: Experimental Lossless Image Codec",
    version = "2.0.0"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compress an input image into a DMC file
    Compress {
        /// Path to input image (PNG)
        input: PathBuf,
        /// Path to output DMC file
        output: PathBuf,
    },
    /// Decompress a DMC file back to an image
    Decompress {
        /// Path to input DMC file
        input: PathBuf,
        /// Path to output reconstructed image (PNG)
        output: PathBuf,
    },
    /// Run benchmark against all images in a directory
    Benchmark {
        /// Directory containing test images
        dir: PathBuf,
    },
    /// Inspect metadata and structure of a DMC compressed file
    Info {
        /// Path to DMC file
        file: PathBuf,
    },
    /// Verify lossless byte equality between original and DMC compressed image
    Verify {
        /// Original image file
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
            let (img, width, height, channels) = load_image(&input)?;
            let raw_size = width * height * channels;

            let encoder = DmcEncoder::new();
            let compressed = encoder.encode(img);
            let elapsed = t0.elapsed();

            fs::write(&output, &compressed)?;
            let dmc_size = compressed.len();
            let ratio = raw_size as f64 / dmc_size as f64;
            let saved = (1.0 - (dmc_size as f64 / raw_size as f64)) * 100.0;

            println!("DMC Compression Complete:");
            println!("  Input:         {} ({}x{}, {} ch)", input.display(), width, height, channels);
            println!("  Output:        {}", output.display());
            println!("  Raw Size:      {:>10} bytes", raw_size);
            println!("  DMC Size:      {:>10} bytes", dmc_size);
            println!("  Ratio:         {:>10.2}x ({:.1}% saved)", ratio, saved);
            println!("  Encoding Time: {:>10.2} ms", elapsed.as_secs_f64() * 1000.0);
        }

        Commands::Decompress { input, output } => {
            let t0 = Instant::now();
            let compressed = fs::read(&input)?;
            let decoder = DmcDecoder::new();
            let recon = decoder.decode(&compressed).map_err(|e| e)?;
            let elapsed = t0.elapsed();

            save_image(&output, &recon, recon.width, recon.height, recon.channels)?;

            println!("DMC Decompression Complete:");
            println!("  Input:         {}", input.display());
            println!("  Output:        {} ({}x{}, {} ch)", output.display(), recon.width, recon.height, recon.channels);
            println!("  Decoding Time: {:>10.2} ms", elapsed.as_secs_f64() * 1000.0);
        }

        Commands::Info { file } => {
            let bytes = fs::read(&file)?;
            let header = DmcHeader::from_bytes(&bytes).map_err(|e| e)?;
            println!("DMC File Information:");
            println!("  Path:            {}", file.display());
            println!("  Dimensions:      {}x{}", header.width, header.height);
            println!("  Channels:        {}", header.channels);
            println!("  Pipeline Mode:   {:?}", header.pipeline_mode);
            println!("  Submode:         {}", header.submode);
            println!("  Entropy Strat:   {:?}", header.entropy_strategy);
            println!("  Total Size:      {} bytes", bytes.len());
            let raw_size = (header.width * header.height * header.channels as u32) as usize;
            println!("  Raw Equivalent:  {} bytes", raw_size);
            println!("  Ratio:           {:.2}x", raw_size as f64 / bytes.len() as f64);
        }

        Commands::Verify {
            original,
            compressed,
        } => {
            let (orig_buf, _, _, _) = load_image(&original)?;
            let comp_bytes = fs::read(&compressed)?;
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

        Commands::Benchmark { dir } => {
            println!("=========================================================================================");
            println!("DMC AUTOMATED CODEC BENCHMARK HARNESS");
            println!("=========================================================================================");
            let mut entries: Vec<_> = fs::read_dir(&dir)?
                .filter_map(|e| e.ok())
                .filter(|e| {
                    if let Some(ext) = e.path().extension() {
                        ext == "png"
                    } else {
                        false
                    }
                })
                .map(|e| e.path())
                .collect();
            entries.sort();

            if entries.is_empty() {
                println!("No PNG files found in {}", dir.display());
                return Ok(());
            }

            let mut total_raw = 0usize;
            let mut total_png = 0usize;
            let mut total_dmc = 0usize;
            let mut total_enc_time = 0.0;
            let mut total_dec_time = 0.0;

            println!(
                "{:<28} | {:>9} | {:>9} | {:>9} | {:>6} | {:>8} | {:>8} | {:>6}",
                "File", "Raw Size", "PNG Size", "DMC Size", "Ratio", "Enc (ms)", "Dec (ms)", "Match"
            );
            println!("{:-<100}", "");

            for path in &entries {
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

                // Lossless verification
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
            println!("=========================================================================================");
        }
    }

    Ok(())
}

