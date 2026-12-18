use serde::{Serialize, de::DeserializeOwned};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("encode: {0}")]
    Encode(String),
    #[error("decode: {0}")]
    Decode(String),
    #[error("frame too short")]
    Short,
    #[error("unknown frame flags {0:#x}")]
    Flags(u8),
    #[error("frame requires a dictionary this codec does not have")]
    NoDictionary,
}

const F_ZSTD: u8 = 1;
const F_DICT: u8 = 2;
const F_JSON: u8 = 4;
/// Payloads below this size are sent uncompressed.
const COMPRESS_MIN: usize = 96;
const MAX_FRAME: usize = 64 << 20;

#[derive(Clone)]
pub struct Codec {
    dict: Option<Arc<Vec<u8>>>,
    json: bool,
    level: i32,
}

impl Default for Codec {
    fn default() -> Self {
        Codec {
            dict: None,
            json: false,
            level: 3,
        }
    }
}

impl Codec {
    /// MessagePack + zstd without a dictionary.
    pub fn plain() -> Codec {
        Codec {
            dict: None,
            json: false,
            level: 3,
        }
    }

    /// Share a zstd dictionary (trained on seed traffic via [`train_dictionary`]).
    pub fn with_dictionary(mut self, dict: Vec<u8>) -> Self {
        self.dict = Some(Arc::new(dict));
        self
    }
    /// JSON debug mode: frames stay self-describing and uncompressed.
    pub fn json_debug(mut self, on: bool) -> Self {
        self.json = on;
        self
    }

    pub fn encode<T: Serialize>(&self, v: &T) -> Result<Vec<u8>, CodecError> {
        if self.json {
            let mut out = vec![F_JSON];
            serde_json::to_writer(&mut out, v).map_err(|e| CodecError::Encode(e.to_string()))?;
            return Ok(out);
        }
        let raw = rmp_serde::to_vec_named(v).map_err(|e| CodecError::Encode(e.to_string()))?;
        if raw.len() < COMPRESS_MIN {
            let mut out = Vec::with_capacity(raw.len() + 1);
            out.push(0);
            out.extend_from_slice(&raw);
            return Ok(out);
        }
        let (flags, body) = match &self.dict {
            Some(d) => {
                let mut c = zstd::bulk::Compressor::with_dictionary(self.level, d)
                    .map_err(|e| CodecError::Encode(e.to_string()))?;
                (
                    F_ZSTD | F_DICT,
                    c.compress(&raw)
                        .map_err(|e| CodecError::Encode(e.to_string()))?,
                )
            }
            None => (
                F_ZSTD,
                zstd::bulk::compress(&raw, self.level)
                    .map_err(|e| CodecError::Encode(e.to_string()))?,
            ),
        };
        if body.len() >= raw.len() {
            let mut out = vec![0];
            out.extend_from_slice(&raw);
            return Ok(out);
        }
        let mut out = Vec::with_capacity(body.len() + 1);
        out.push(flags);
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn decode<T: DeserializeOwned>(&self, frame: &[u8]) -> Result<T, CodecError> {
        self.decode_within(frame, MAX_FRAME)
    }

    /// [`Codec::decode`], refusing a payload over `max` bytes once inflated.
    pub fn decode_within<T: DeserializeOwned>(
        &self,
        frame: &[u8],
        max: usize,
    ) -> Result<T, CodecError> {
        let (&flags, body) = frame.split_first().ok_or(CodecError::Short)?;
        if flags & !(F_ZSTD | F_DICT | F_JSON) != 0 {
            return Err(CodecError::Flags(flags));
        }
        if flags & F_ZSTD == 0 && body.len() > max {
            return Err(CodecError::Decode("payload too large".into()));
        }
        if flags & F_JSON != 0 {
            return serde_json::from_slice(body).map_err(|e| CodecError::Decode(e.to_string()));
        }
        if flags & F_ZSTD == 0 {
            return rmp_serde::from_slice(body).map_err(|e| CodecError::Decode(e.to_string()));
        }
        let raw = if flags & F_DICT != 0 {
            let d = self.dict.as_ref().ok_or(CodecError::NoDictionary)?;
            let mut dc = zstd::bulk::Decompressor::with_dictionary(d)
                .map_err(|e| CodecError::Decode(e.to_string()))?;
            dc.decompress(body, max)
                .map_err(|e| CodecError::Decode(e.to_string()))?
        } else {
            zstd::bulk::decompress(body, max).map_err(|e| CodecError::Decode(e.to_string()))?
        };
        rmp_serde::from_slice(&raw).map_err(|e| CodecError::Decode(e.to_string()))
    }
}

/// Train a zstd dictionary from sample messages (each encoded uncompressed).
pub fn train_dictionary<T: Serialize>(
    samples: &[T],
    max_size: usize,
) -> Result<Vec<u8>, CodecError> {
    let raw: Vec<Vec<u8>> = samples
        .iter()
        .map(|s| rmp_serde::to_vec_named(s).map_err(|e| CodecError::Encode(e.to_string())))
        .collect::<Result<_, _>>()?;
    zstd::dict::from_samples(&raw, max_size).map_err(|e| CodecError::Encode(e.to_string()))
}

/// Length-prefixed (u32 LE) framing for streams.
pub fn write_length_prefixed(out: &mut Vec<u8>, frame: &[u8]) {
    out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
    out.extend_from_slice(frame);
}
/// Pops one frame from `buf` if complete.
pub fn read_length_prefixed(buf: &mut Vec<u8>) -> Option<Vec<u8>> {
    if buf.len() < 4 {
        return None;
    }
    let n = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if buf.len() < 4 + n {
        return None;
    }
    let frame = buf[4..4 + n].to_vec();
    buf.drain(..4 + n);
    Some(frame)
}
