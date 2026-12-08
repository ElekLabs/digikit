//! Byte parameters of a request: hex text and base64 bytes.

use super::*;

/// Bytes from a hex string (no separators; an even number of digits).
pub(super) fn decode_hex(text: &str) -> Result<Vec<u8>, String> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return Err("hex is an even number of hex digits".into());
    }
    (0..text.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&text[i..i + 2], 16).map_err(|_| format!("hex: bad digits at {i}"))
        })
        .collect()
}

/// The `bytes` (hex string or array of numbers) or `file` of the input methods.
pub(super) fn bytes_param(p: &Params) -> Result<Vec<u8>, RpcError> {
    let data = match (p.get("bytes"), p.opt_str("file")?) {
        (Some(Value::String(hex)), None) => {
            let digits: Vec<u8> = hex.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
            if !digits.len().is_multiple_of(2) || !digits.iter().all(u8::is_ascii_hexdigit) {
                return Err(RpcError::bad_params(
                    "bytes is an even number of hex digits",
                ));
            }
            digits
                .chunks(2)
                .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap_or("0"), 16).unwrap_or(0))
                .collect::<Vec<u8>>()
        }
        (Some(Value::Array(items)), None) => items
            .iter()
            .map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(|| RpcError::bad_params("bytes holds numbers 0..255"))?,
        (None, Some(path)) => {
            std::fs::read(path).map_err(|e| RpcError::io(format!("{path}: {e}")))?
        }
        _ => {
            return Err(RpcError::bad_params(
                "give bytes (hex string or array) or file",
            ));
        }
    };
    Ok(data)
}

#[cfg(test)]
mod tests;
