use std::io::{Read, Write};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;

/// Decompresses a Palworld .sav file, returning the raw GVAS bytes, the original save type, and the magic bytes.
pub fn decompress_sav(input_bytes: &[u8]) -> Result<(Vec<u8>, u8, Vec<u8>), String> {
    if input_bytes.len() < 12 {
        return Err("File too short to be a Palworld save".to_string());
    }

    let uncompressed_len = u32::from_le_bytes(input_bytes[0..4].try_into().unwrap()) as usize;
    let _compressed_len = u32::from_le_bytes(input_bytes[4..8].try_into().unwrap()) as usize;
    let magic = &input_bytes[8..11];
    let save_type = input_bytes[11];

    if magic != b"PlZ" && magic != b"PlM" {
        // Not a compressed Palworld save, return raw bytes
        return Ok((input_bytes.to_vec(), 0x30, magic.to_vec()));
    }

    let payload = &input_bytes[12..];

    if magic == b"PlM" {
        // Oodle Kraken compression
        let mut decompressed = vec![0u8; uncompressed_len];
        let mut extractor = oozextract::Extractor::new();
        extractor.read_from_slice(payload, &mut decompressed)
            .map_err(|e| format!("Failed to decompress Oodle Kraken stream (PlM): {:?}", e))?;
        return Ok((decompressed, save_type, magic.to_vec()));
    }

    match save_type {
        0x30 => {
            // Uncompressed GVAS
            Ok((payload.to_vec(), 0x30, magic.to_vec()))
        }
        0x31 => {
            // Single zlib compression
            let mut decoder = ZlibDecoder::new(payload);
            let mut decompressed = Vec::with_capacity(uncompressed_len);
            decoder.read_to_end(&mut decompressed)
                .map_err(|e| format!("Failed to decompress zlib (type 0x31): {}", e))?;
            Ok((decompressed, 0x31, magic.to_vec()))
        }
        0x32 => {
            // Double zlib compression (e.g. Level.sav)
            // First level: decompress outer payload to get intermediate raw zlib stream
            let mut decoder1 = ZlibDecoder::new(payload);
            let mut intermediate = Vec::with_capacity(uncompressed_len);
            decoder1.read_to_end(&mut intermediate)
                .map_err(|e| format!("Failed first level decompress (type 0x32): {}", e))?;

            // Second level: decompress intermediate raw zlib stream to get final GVAS bytes
            let mut decoder2 = ZlibDecoder::new(&intermediate[..]);
            let mut decompressed = Vec::new();
            decoder2.read_to_end(&mut decompressed)
                .map_err(|e| format!("Failed second level decompress (type 0x32): {}", e))?;

            Ok((decompressed, 0x32, magic.to_vec()))
        }
        _ => Err(format!("Unknown Palworld save type: {}", save_type)),
    }
}

/// Compresses raw GVAS bytes back into a Palworld .sav file structure according to the target save_type and magic.
pub fn compress_sav(gvas_bytes: &[u8], save_type: u8, magic: &[u8]) -> Result<Vec<u8>, String> {
    let mut magic_to_use = if magic.len() == 3 { magic } else { b"PlZ" };
    let mut save_type_to_use = save_type;

    if magic_to_use == b"PlM" {
        // Since we cannot compress using Oodle, downgrade to standard PlZ zlib (type 0x31)
        magic_to_use = b"PlZ";
        save_type_to_use = 0x31;
    }

    match save_type_to_use {
        0x30 => {
            // Uncompressed: 12-byte header + payload
            let mut out = Vec::new();
            out.extend_from_slice(&(gvas_bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&(gvas_bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(magic_to_use);
            out.push(0x30);
            out.extend_from_slice(gvas_bytes);
            Ok(out)
        }
        0x31 => {
            // Compress with zlib
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(gvas_bytes)
                .map_err(|e| format!("Failed to write to zlib encoder: {}", e))?;
            let compressed = encoder.finish()
                .map_err(|e| format!("Failed to finish zlib compression: {}", e))?;

            let mut out = Vec::new();
            out.extend_from_slice(&(gvas_bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            out.extend_from_slice(magic_to_use);
            out.push(0x31);
            out.extend_from_slice(&compressed);
            Ok(out)
        }
        0x32 => {
            // Double compression:
            // 1. Compress GVAS bytes to raw zlib bytes (intermediate)
            let mut encoder1 = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder1.write_all(gvas_bytes)
                .map_err(|e| format!("Failed first level zlib compression: {}", e))?;
            let intermediate = encoder1.finish()
                .map_err(|e| format!("Failed to finish first level zlib compression: {}", e))?;

            // 2. Compress intermediate bytes to raw zlib bytes (compressed)
            let mut encoder2 = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder2.write_all(&intermediate)
                .map_err(|e| format!("Failed second level zlib compression: {}", e))?;
            let compressed = encoder2.finish()
                .map_err(|e| format!("Failed to finish second level zlib compression: {}", e))?;

            // 3. Prepend 12-byte header
            let mut out = Vec::new();
            out.extend_from_slice(&(intermediate.len() as u32).to_le_bytes());
            out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            out.extend_from_slice(magic_to_use);
            out.push(0x32);
            out.extend_from_slice(&compressed);
            Ok(out)
        }
        _ => {
            // Fallback for raw GVAS with no header
            Ok(gvas_bytes.to_vec())
        }
    }
}
