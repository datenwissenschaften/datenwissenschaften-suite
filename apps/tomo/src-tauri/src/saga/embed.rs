//! Saga's local embedding model (multilingual-e5-small, int8 ONNX) on ONNX Runtime through fastembed,
//! loaded from the files `tomo_core::saga::semantic::ensure_model` downloaded and checked.

use fastembed::{InitOptionsUserDefined, Pooling, TextEmbedding, TokenizerFiles, UserDefinedEmbeddingModel};
use std::path::Path;
use std::sync::Mutex;
use suite_i18n::tr;
use tomo_core::saga::semantic::{normalize, MODEL_FILES, MODEL_ID};
use tomo_core::saga::Embedder;

pub struct Local {
    model: Mutex<TextEmbedding>,
}

impl Local {
    pub fn load(dir: &Path) -> Result<Local, String> {
        let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| tr!("Model file {name}: {error}", name = name, error = e));
        let tokenizer = TokenizerFiles {
            tokenizer_file: read("tokenizer.json")?,
            config_file: read("config.json")?,
            special_tokens_map_file: read("special_tokens_map.json")?,
            tokenizer_config_file: read("tokenizer_config.json")?,
        };
        let model = UserDefinedEmbeddingModel::new(read(MODEL_FILES[0].name)?, tokenizer).with_pooling(Pooling::Mean);
        // One thread: the caller's, which runs in Windows' background mode while indexing.
        let options = InitOptionsUserDefined::new().with_max_length(512).with_intra_threads(1);
        let model = TextEmbedding::try_new_from_user_defined(model, options).map_err(|e| tr!("Model: {error}", error = e))?;
        Ok(Local { model: Mutex::new(model) })
    }

    /// One text per call: the int8 model quantizes activations per batch, so batching would make
    /// vectors depend on their neighbours.
    fn embed(&self, text: String) -> Result<Vec<f32>, String> {
        let mut model = self.model.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = model.embed(vec![text], None).map_err(|e| tr!("Embedding: {error}", error = e))?;
        out.pop().map(normalize).ok_or_else(|| tr!("Embedding: no vector"))
    }
}

/// E5 models expect "passage: " before indexed text and "query: " before questions.
impl Embedder for Local {
    fn id(&self) -> &str {
        MODEL_ID
    }

    fn passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        texts.iter().map(|t| self.embed(format!("passage: {t}"))).collect()
    }

    fn query(&self, text: &str) -> Result<Vec<f32>, String> {
        self.embed(format!("query: {text}"))
    }
}
