use sha2::{Digest, Sha256};

pub const MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ProcessedMedia {
    pub content_type: &'static str,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
    pub sha256_hex: String,
    pub exif_stripped: bool,
}

/// Validates upload size and magic bytes, strips image metadata (EXIF/XMP/text chunks),
/// and computes the SHA-256 hex digest of the stored bytes.
pub fn process_upload(raw: &[u8]) -> Result<ProcessedMedia, String> {
    if raw.is_empty() {
        return Err("Uploaded file is empty.".to_string());
    }
    if raw.len() > MAX_UPLOAD_BYTES {
        return Err("File exceeds the 5 MB upload limit.".to_string());
    }

    let (content_type, extension, clean_bytes, exif_stripped) = if is_jpeg(raw) {
        ("image/jpeg", "jpg", strip_jpeg_metadata(raw)?, true)
    } else if is_png(raw) {
        ("image/png", "png", strip_png_metadata(raw)?, true)
    } else if is_webp(raw) {
        ("image/webp", "webp", strip_webp_metadata(raw)?, true)
    } else if is_pdf(raw) {
        ("application/pdf", "pdf", raw.to_vec(), false)
    } else {
        return Err(
            "Unsupported file type. Upload a JPEG, PNG, WebP image, or PDF document.".to_string(),
        );
    };

    if clean_bytes.is_empty() || clean_bytes.len() > MAX_UPLOAD_BYTES {
        return Err("Processed file size is invalid.".to_string());
    }

    let sha256_hex = hex::encode(Sha256::digest(&clean_bytes));

    Ok(ProcessedMedia {
        content_type,
        extension,
        bytes: clean_bytes,
        sha256_hex,
        exif_stripped,
    })
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF
}

fn is_png(bytes: &[u8]) -> bool {
    const PNG_SIG: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.len() >= 8 && bytes[..8] == PNG_SIG
}

fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

fn is_pdf(bytes: &[u8]) -> bool {
    bytes.len() >= 5 && &bytes[0..5] == b"%PDF-"
}

/// Strips JPEG APP1–APP15 (EXIF/XMP/IPTC/ICC) and COM comment segments.
fn strip_jpeg_metadata(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[0..2]); // SOI (0xFF 0xD8)

    let mut pos = 2usize;
    while pos < bytes.len() {
        if bytes[pos] != 0xFF {
            return Err("Malformed JPEG segment marker.".to_string());
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;

        if marker == 0xD9 {
            // EOI
            out.extend_from_slice(&[0xFF, 0xD9]);
            break;
        }
        if marker == 0xDA {
            // SOS: copy header and entropy-coded scan through EOF
            out.extend_from_slice(&[0xFF, 0xDA]);
            out.extend_from_slice(&bytes[pos..]);
            break;
        }
        if matches!(marker, 0x01 | 0xD0..=0xD7) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        if pos + 2 > bytes.len() {
            return Err("Truncated JPEG segment length.".to_string());
        }
        let seg_len = usize::from(u16::from_be_bytes([bytes[pos], bytes[pos + 1]]));
        if seg_len < 2 || pos + seg_len > bytes.len() {
            return Err("Invalid JPEG segment length.".to_string());
        }

        let is_metadata = matches!(marker, 0xE1..=0xEF | 0xFE);
        if !is_metadata {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&bytes[pos..pos + seg_len]);
        }
        pos += seg_len;
    }

    Ok(out)
}

/// Strips PNG eXIf, tEXt, zTXt, iTXt, and tIME metadata chunks.
fn strip_png_metadata(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[0..8]); // PNG signature

    let mut pos = 8usize;
    while pos < bytes.len() {
        if pos + 12 > bytes.len() {
            return Err("Truncated PNG chunk header.".to_string());
        }
        let data_len = u32::from_be_bytes([
            bytes[pos],
            bytes[pos + 1],
            bytes[pos + 2],
            bytes[pos + 3],
        ]) as usize;
        let chunk_type = &bytes[pos + 4..pos + 8];
        let total_len = data_len
            .checked_add(12)
            .ok_or_else(|| "Invalid PNG chunk length.".to_string())?;
        let chunk_end = pos
            .checked_add(total_len)
            .ok_or_else(|| "Invalid PNG chunk bounds.".to_string())?;
        if chunk_end > bytes.len() {
            return Err("Truncated PNG chunk payload.".to_string());
        }

        let is_metadata = matches!(chunk_type, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME");
        if !is_metadata {
            out.extend_from_slice(&bytes[pos..chunk_end]);
        }
        pos = chunk_end;
    }

    Ok(out)
}

/// Strips WebP EXIF and XMP metadata chunks and updates the RIFF container length.
fn strip_webp_metadata(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[0..12]); // RIFF + placeholder size + WEBP

    let mut pos = 12usize;
    while pos < bytes.len() {
        if pos + 8 > bytes.len() {
            return Err("Truncated WebP chunk header.".to_string());
        }
        let fourcc = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let padded_size = chunk_size + (chunk_size % 2);
        let chunk_end = pos
            .checked_add(8)
            .and_then(|v| v.checked_add(padded_size))
            .ok_or_else(|| "Invalid WebP chunk bounds.".to_string())?;
        if chunk_end > bytes.len() {
            return Err("Truncated WebP chunk payload.".to_string());
        }

        let is_metadata = matches!(fourcc, b"EXIF" | b"XMP ");
        if !is_metadata {
            let start_idx = out.len();
            out.extend_from_slice(&bytes[pos..chunk_end]);
            // Clear EXIF (0x08) and XMP (0x04) flags in VP8X extended header if present.
            if fourcc == b"VP8X" && chunk_size >= 1 {
                out[start_idx + 8] &= !(0x08 | 0x04);
            }
        }
        pos = chunk_end;
    }

    let riff_size = u32::try_from(out.len().saturating_sub(8))
        .map_err(|_| "WebP output exceeds RIFF size limit.".to_string())?;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut chunk = Vec::with_capacity(12 + data.len());
        chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
        chunk.extend_from_slice(chunk_type);
        chunk.extend_from_slice(data);
        chunk.extend_from_slice(&[0u8; 4]); // placeholder CRC for structural test
        chunk
    }

    #[test]
    fn rejects_empty_and_spoofed_bytes() {
        assert!(process_upload(&[]).is_err());
        assert!(process_upload(b"<html><script>alert(1)</script></html>").is_err());
        assert!(process_upload(b"not a real jpeg").is_err());
    }

    #[test]
    fn strips_jpeg_app1_exif_while_preserving_header() {
        let mut jpeg = Vec::new();
        jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI
        // APP0 (JFIF) - should be kept
        jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00]);
        // APP1 (EXIF) - should be stripped
        jpeg.extend_from_slice(&[
            0xFF, 0xE1, 0x00, 0x0A, b'E', b'x', b'i', b'f', 0x00, 0x00, b'G', b'P',
        ]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]); // EOI

        let processed = process_upload(&jpeg).expect("valid jpeg");
        assert_eq!(processed.content_type, "image/jpeg");
        assert!(processed.exif_stripped);
        assert!(processed.bytes.starts_with(&[0xFF, 0xD8, 0xFF, 0xE0]));
        assert!(processed.bytes.ends_with(&[0xFF, 0xD9]));
        assert!(!processed.bytes.windows(4).any(|w| w == b"Exif"));
    }

    #[test]
    fn strips_png_exif_and_text_chunks() {
        let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        png.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
        png.extend_from_slice(&png_chunk(b"eXIf", b"GPS-LAT-LONG-SECRET"));
        png.extend_from_slice(&png_chunk(b"tEXt", b"Author\0RealName"));
        png.extend_from_slice(&png_chunk(b"IEND", &[]));

        let processed = process_upload(&png).expect("valid png");
        assert_eq!(processed.content_type, "image/png");
        assert!(processed.exif_stripped);
        assert!(processed.bytes.windows(4).any(|w| w == b"IHDR"));
        assert!(processed.bytes.windows(4).any(|w| w == b"IEND"));
        assert!(!processed.bytes.windows(4).any(|w| w == b"eXIf"));
        assert!(!processed.bytes.windows(4).any(|w| w == b"tEXt"));
    }

    #[test]
    fn accepts_pdf_without_exif_stripping() {
        let pdf = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n%%EOF\n";
        let processed = process_upload(pdf).expect("valid pdf");
        assert_eq!(processed.content_type, "application/pdf");
        assert!(!processed.exif_stripped);
        assert_eq!(processed.bytes, pdf);
    }
}
