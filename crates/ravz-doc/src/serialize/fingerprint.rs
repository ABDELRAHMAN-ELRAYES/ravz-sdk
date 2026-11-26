//! Deterministic pure-`std` SHA-256 content fingerprinting over canonical document bytes (`SER-004`).

use crate::model::document::Document;
use crate::model::error::DocumentError;

use super::encoder::encode_document;

const SHA256_H0: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Cryptographic content fingerprint of a canonical [`Document`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Fingerprint {
    pub algorithm: &'static str,
    pub hex: String,
}

impl Fingerprint {
    pub const ALGORITHM_SHA256: &'static str = "sha256";

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.hex
    }
}

/// Computes pure-`std` SHA-256 digest bytes per FIPS 180-4.
#[must_use]
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);

    let full_chunks = data.len() / 64;
    for chunk_idx in 0..full_chunks {
        let start = chunk_idx * 64;
        if let Some(block) = data.get(start..start + 64) {
            compress_block(&mut h, block);
        }
    }

    let rem = data.get(full_chunks * 64..).unwrap_or(&[]);
    let mut padded = [0u8; 128];
    let rem_len = rem.len();
    if let Some(dst) = padded.get_mut(..rem_len) {
        dst.copy_from_slice(rem);
    }
    if let Some(slot) = padded.get_mut(rem_len) {
        *slot = 0x80;
    }

    let total_pad_len = if rem_len + 9 <= 64 { 64 } else { 128 };
    let len_bytes = bit_len.to_be_bytes();
    if let Some(dst) = padded.get_mut(total_pad_len - 8..total_pad_len) {
        dst.copy_from_slice(&len_bytes);
    }

    compress_block(&mut h, &padded[..64]);
    if total_pad_len == 128 {
        compress_block(&mut h, &padded[64..128]);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        let b = word.to_be_bytes();
        if let Some(dst) = out.get_mut(i * 4..i * 4 + 4) {
            dst.copy_from_slice(&b);
        }
    }
    out
}

fn compress_block(h: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for (i, slot) in w.iter_mut().enumerate().take(16) {
        let off = i * 4;
        let b0 = u32::from(block.get(off).copied().unwrap_or(0));
        let b1 = u32::from(block.get(off + 1).copied().unwrap_or(0));
        let b2 = u32::from(block.get(off + 2).copied().unwrap_or(0));
        let b3 = u32::from(block.get(off + 3).copied().unwrap_or(0));
        *slot = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}

/// Computes lowercase hex SHA-256 digest of arbitrary bytes.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256_bytes(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0F) as usize] as char);
    }
    out
}

/// Computes deterministic SHA-256 [`Fingerprint`] over canonical JSON serialization of `doc`.
pub fn compute_document_fingerprint(doc: &Document) -> Result<Fingerprint, DocumentError> {
    let canonical = encode_document(doc)?;
    Ok(Fingerprint {
        algorithm: Fingerprint::ALGORITHM_SHA256,
        hex: sha256_hex(canonical.as_bytes()),
    })
}

/// Recomputes `doc`'s canonical fingerprint and rejects any mismatch (`SER-001`).
/// External fingerprints are never trusted without recomputation.
pub fn verify_document_fingerprint(
    doc: &Document,
    expected_hex: &str,
) -> Result<Fingerprint, DocumentError> {
    let actual = compute_document_fingerprint(doc)?;
    if actual.hex != expected_hex {
        return Err(DocumentError::MalformedJson {
            offset: 0,
            reason: format!(
                "fingerprint mismatch: expected {expected_hex}, computed {}",
                actual.hex
            ),
        });
    }
    Ok(actual)
}
