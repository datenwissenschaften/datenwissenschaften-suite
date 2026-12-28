//! The local semantic index: chunking, the embedder interface, the pinned model download and the
//! reciprocal rank fusion that merges keyword and vector hits.

use super::Hit;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use suite_i18n::tr;

/// Turns text into vectors. The app runs a local ONNX model; tests use a fake.
pub trait Embedder: Sync {
    /// Names the model; vectors made by another model are rebuilt.
    fn id(&self) -> &str;
    fn passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String>;
    fn query(&self, text: &str) -> Result<Vec<f32>, String>;
}

/// About 380 tokens per chunk (German averages ~1.35 tokens a word), under the model's 512.
const CHUNK_WORDS: usize = 280;
const OVERLAP_WORDS: usize = 40;

/// A page's text in overlapping chunks of about 280 words.
pub fn chunks(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < words.len() {
        let end = (start + CHUNK_WORDS).min(words.len());
        out.push(words[start..end].join(" "));
        if end == words.len() {
            break;
        }
        start = end - OVERLAP_WORDS;
    }
    out
}

/// The first `n` words of `text`.
pub fn words(text: &str, n: usize) -> String {
    let mut w: Vec<&str> = text.split_whitespace().take(n + 1).collect();
    let more = w.len() > n;
    w.truncate(n);
    w.join(" ") + if more { "…" } else { "" }
}

/// Scales `v` to length 1, so the dot product is the cosine similarity.
pub fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if len > 0.0 {
        v.iter_mut().for_each(|x| *x /= len);
    }
    v
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn from_blob(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

/// Reciprocal rank fusion: each list adds `weight / (60 + rank)` to a document; the best page of a
/// document is the one from the first list that has it (keyword hits carry marked snippets).
pub fn fuse(lists: &[(f64, &[Hit])], limit: usize) -> Vec<Hit> {
    let mut score: HashMap<&str, f64> = HashMap::new();
    let mut order: Vec<&Hit> = Vec::new();
    for (weight, hits) in lists {
        for (rank, hit) in hits.iter().enumerate() {
            *score.entry(hit.path.as_str()).or_insert_with(|| {
                order.push(hit);
                0.0
            }) += weight / (60.0 + rank as f64 + 1.0);
        }
    }
    order.sort_by(|a, b| score[b.path.as_str()].total_cmp(&score[a.path.as_str()]));
    order.into_iter().take(limit).cloned().collect()
}

/// One file of the model, pinned by its SHA-256.
pub struct ModelFile {
    pub name: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

/// multilingual-e5-small (intfloat, MIT): 100 languages, German and English among its best, 384
/// dimensions, int8-quantised ONNX export (118 MB) from the official repository, pinned to a revision.
pub const MODEL_ID: &str = "intfloat/multilingual-e5-small@614241f6/onnx/model_qint8_avx512_vnni";
pub const MODEL_URL: &str = "https://huggingface.co/intfloat/multilingual-e5-small/resolve/614241f622f53c4eeff9890bdc4f31cfecc418b3/onnx";
pub const MODEL_FILES: [ModelFile; 5] = [
    ModelFile {
        name: "model_qint8_avx512_vnni.onnx",
        sha256: "dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88",
        size: 118_346_824,
    },
    ModelFile {
        name: "tokenizer.json",
        sha256: "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
        size: 17_082_730,
    },
    ModelFile {
        name: "config.json",
        sha256: "bbb7c1333fc4b3e27fbc9cd5d2070aabcc1d4dfb99917c3633e772f97545a6b6",
        size: 653,
    },
    ModelFile {
        name: "special_tokens_map.json",
        sha256: "d05497f1da52c5e09554c0cd874037a083e1dc1b9cfd48034d1c717f1afc07a7",
        size: 167,
    },
    ModelFile {
        name: "tokenizer_config.json",
        sha256: "a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b",
        size: 443,
    },
];

/// Downloads the files missing from `dir` (a file of the right size counts as present), checks each
/// against its SHA-256 and only then moves it into place. `progress` gets (bytes done, bytes total).
/// Returns how many files were downloaded.
pub fn ensure_model(dir: &Path, base: &str, files: &[ModelFile], progress: &dyn Fn(u64, u64)) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| tr!("Model folder: {error}", error = e))?;
    let missing: Vec<&ModelFile> = files
        .iter()
        .filter(|f| std::fs::metadata(dir.join(f.name)).map_or(true, |m| m.len() != f.size))
        .collect();
    let total: u64 = missing.iter().map(|f| f.size).sum();
    // No overall timeout: 118 MB can take minutes; a stalled connection still ends at the OS's limit.
    let http = super::claude::http(None);
    let mut done = 0;
    for f in &missing {
        let part = dir.join(format!("{}.part", f.name));
        let result = (|| {
            let mut res = http
                .get(format!("{base}/{}", f.name))
                .send()
                .and_then(|r| r.error_for_status())
                .map_err(|e| tr!("Model download: {error}", error = e))?;
            let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
            let mut hash = Sha256::new();
            let mut buf = vec![0u8; 1 << 16];
            loop {
                let n = res.read(&mut buf).map_err(|e| tr!("Model download: {error}", error = e))?;
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
                out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                done += n as u64;
                progress(done, total);
            }
            let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if got != f.sha256 {
                return Err(tr!("{file} failed its checksum, so it was not used", file = f.name));
            }
            drop(out);
            std::fs::rename(&part, dir.join(f.name)).map_err(|e| e.to_string())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        result?;
    }
    Ok(missing.len())
}
