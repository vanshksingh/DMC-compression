use std::fs;
use std::time::Instant;
use dmc_core::entropy::paq_cm::{paq_cm_compress, paq_cm_decompress, PaqPreset};

fn main() {
    let enwik_path = "benchmarks/r1_gate/enwik8";
    let data = fs::read(enwik_path).expect("Read enwik8 failed");
    
    for &size in &[10_000, 50_000, 100_000, 250_000, 500_000, 1_000_000] {
        if size > data.len() { break; }
        let slice = &data[..size];
        
        let t0 = Instant::now();
        let comp = paq_cm_compress(slice, PaqPreset::Max);
        let enc_time = t0.elapsed();
        
        let t1 = Instant::now();
        let recon = paq_cm_decompress(&comp, slice.len()).expect("Decomp failed");
        let dec_time = t1.elapsed();
        assert_eq!(recon, slice);
        
        println!("Size: {:>7} B | DMC PAQ Fast: {:>7} B ({:.2}%) | Enc: {:>6.2} ms | Dec: {:>6.2} ms",
            size, comp.len(), (comp.len() as f64 / size as f64) * 100.0,
            enc_time.as_secs_f64() * 1000.0, dec_time.as_secs_f64() * 1000.0
        );
    }
}
