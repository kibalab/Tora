//! A single-request, single-worker ABI for Rust on wasm32-unknown-unknown.
//! No native files, network or persistent state. Metadata is length-prefixed
//! JSON followed by the raw file bytes (or a ZIP for export).
use serde_json::{json, Value};
use std::cell::RefCell;
use tora_editor_core::{Error, Files, Result};
mod commands;

const MAX_BUFFER: usize = 28 * 1024 * 1024;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_COUNT: usize = 500;
const LIMIT: &str = "브라우저 프로젝트는 파일 500개, 합계 16 MiB까지 저장할 수 있습니다.";
fn bad(message: &str) -> Error {
    Error {
        status: 400,
        message: message.to_owned(),
    }
}
fn invalid() -> Error {
    bad("잘못된 요청입니다.")
}
fn limit() -> Error {
    Error {
        status: 413,
        message: LIMIT.to_string(),
    }
}
fn path_valid(path: &str) -> bool {
    !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|s| !s.is_empty() && !s.starts_with('.'))
}

struct Reply {
    result: Value,
    files: Option<Files>,
    archive: Option<Vec<u8>>,
}
impl Reply {
    fn plain(result: Value) -> Self {
        Self {
            result,
            files: None,
            archive: None,
        }
    }
    fn encode(self) -> Result<Vec<u8>> {
        let mut header = json!({"result":self.result});
        if let Some(files) = &self.files {
            if files.len() > MAX_COUNT || files.values().map(Vec::len).sum::<usize>() > MAX_BYTES {
                return Err(limit());
            }
            header["sizes"] = files
                .iter()
                .map(|(path, bytes)| json!([path, bytes.len()]))
                .collect();
        }
        if self.archive.is_some() {
            header["archive"] = Value::Bool(true);
        }
        let mut out = frame(&header);
        if let Some(files) = self.files {
            for data in files.into_values() {
                out.extend(data);
            }
        }
        if let Some(bytes) = self.archive {
            out.extend(bytes);
        }
        Ok(out)
    }
}

fn frame(header: &Value) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0];
    serde_json::to_writer(&mut out, header)
        .expect("JSON values can always be written to a byte vector");
    let len = (out.len() - 4) as u32;
    out[..4].copy_from_slice(&len.to_le_bytes());
    out
}

fn command(input: &[u8]) -> Result<Vec<u8>> {
    if input.len() < 4 || input.len() > MAX_BUFFER {
        return Err(invalid());
    }
    let len = u32::from_le_bytes(input[..4].try_into().unwrap()) as usize;
    let (raw, mut data) = input[4..].split_at_checked(len).ok_or_else(invalid)?;
    let header: Value = serde_json::from_slice(raw).map_err(|_| invalid())?;
    let sizes = header["sizes"].as_array().ok_or_else(invalid)?;
    if sizes.len() > MAX_COUNT || data.len() > MAX_BYTES {
        return Err(limit());
    }
    let mut files = Files::new();
    for item in sizes {
        let path = item[0]
            .as_str()
            .filter(|s| path_valid(s))
            .ok_or_else(invalid)?;
        let len = item[1]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(invalid)?;
        let (bytes, rest) = data.split_at_checked(len).ok_or_else(invalid)?;
        if files.insert(path.into(), bytes.to_vec()).is_some() {
            return Err(invalid());
        }
        data = rest;
    }
    if !data.is_empty() {
        return Err(invalid());
    }
    for key in files.keys() {
        if key
            .match_indices('/')
            .any(|(i, _)| files.contains_key(&key[..i]))
        {
            return Err(invalid());
        }
    }
    commands::execute(&header, files)?.encode()
}

thread_local! {static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}

/// Reserve exactly one input frame. The worker fills it before the next ABI
/// call. No raw pointers supplied by JavaScript are ever dereferenced in Rust.
#[no_mangle]
pub extern "C" fn tora_input(size: usize) -> *mut u8 {
    if !(4..=MAX_BUFFER).contains(&size) {
        return std::ptr::null_mut();
    }
    BUFFER.with_borrow_mut(|v| {
        v.resize(size, 0);
        v.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn tora_run() -> *const u8 {
    BUFFER.with_borrow_mut(|v| {
        *v = command(v)
            .unwrap_or_else(|error| frame(&json!({"error":error.message,"status":error.status})));
        v.as_ptr()
    })
}
#[no_mangle]
pub extern "C" fn tora_length() -> usize {
    BUFFER.with_borrow(Vec::len)
}

#[cfg(test)]
mod tests;
