use axum::body::Body;
use axum::response::Response;
use http::response::Parts;
use http::{HeaderName, HeaderValue, StatusCode, header};
use serde::{Deserialize, Serialize};

use crate::RedisError;

const META_LEN_PREFIX_BYTES: usize = 4;

#[derive(Debug, Serialize, Deserialize)]
struct CachedHttpResponseMeta {
    status: u16,
    headers: Vec<(String, Vec<u8>)>,
}

pub(crate) struct CachedHttpResponse {
    status: u16,
    headers: Vec<(String, Vec<u8>)>,
    body: Vec<u8>,
}

impl CachedHttpResponse {
    pub(crate) fn from_parts(parts: &Parts, body: Vec<u8>) -> Self {
        let mut headers = Vec::new();
        for (name, value) in &parts.headers {
            if is_skipped_header(name) {
                continue;
            }
            headers.push((name.as_str().to_owned(), value.as_bytes().to_vec()));
        }

        Self {
            status: parts.status.as_u16(),
            headers,
            body,
        }
    }

    pub(crate) fn encode(&self) -> Result<Vec<u8>, RedisError> {
        let meta = CachedHttpResponseMeta {
            status: self.status,
            headers: self.headers.clone(),
        };
        let meta_bytes = serde_json::to_vec(&meta)?;
        let meta_len = u32::try_from(meta_bytes.len()).map_err(|_| {
            RedisError::InvalidConfig("cached response metadata exceeds u32 length".to_owned())
        })?;

        let mut encoded =
            Vec::with_capacity(META_LEN_PREFIX_BYTES + meta_bytes.len() + self.body.len());
        encoded.extend_from_slice(&meta_len.to_be_bytes());
        encoded.extend_from_slice(&meta_bytes);
        encoded.extend_from_slice(&self.body);
        Ok(encoded)
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, RedisError> {
        if bytes.len() < META_LEN_PREFIX_BYTES {
            return Err(RedisError::Backend(
                "corrupt cached HTTP response: truncated header length".to_owned(),
            ));
        }

        let len_slice: [u8; META_LEN_PREFIX_BYTES] =
            bytes[..META_LEN_PREFIX_BYTES].try_into().map_err(|_| {
                RedisError::Backend("corrupt cached HTTP response: invalid length".to_owned())
            })?;
        let meta_len = u32::from_be_bytes(len_slice) as usize;
        let meta_end = META_LEN_PREFIX_BYTES.saturating_add(meta_len);
        if bytes.len() < meta_end {
            return Err(RedisError::Backend(
                "corrupt cached HTTP response: truncated metadata".to_owned(),
            ));
        }

        let meta: CachedHttpResponseMeta =
            serde_json::from_slice(&bytes[META_LEN_PREFIX_BYTES..meta_end])?;
        let body = bytes[meta_end..].to_vec();

        Ok(Self {
            status: meta.status,
            headers: meta.headers,
            body,
        })
    }

    pub(crate) fn into_response(self) -> Result<Response, RedisError> {
        let status = StatusCode::from_u16(self.status).map_err(|err| {
            RedisError::Backend(format!("invalid cached status code {}: {err}", self.status))
        })?;

        let mut response = Response::new(Body::from(self.body));
        *response.status_mut() = status;

        let header_map = response.headers_mut();
        for (name, raw_value) in self.headers {
            let Ok(header_name) = HeaderName::from_bytes(name.as_bytes()) else {
                continue;
            };
            let Ok(header_value) = HeaderValue::from_bytes(&raw_value) else {
                continue;
            };
            header_map.append(header_name, header_value);
        }
        header_map.insert(
            HeaderName::from_static("x-cache"),
            HeaderValue::from_static("HIT"),
        );

        Ok(response)
    }
}

fn is_skipped_header(name: &HeaderName) -> bool {
    *name == header::CONNECTION
        || *name == header::CONTENT_LENGTH
        || *name == header::TRANSFER_ENCODING
        || *name == header::TE
        || *name == header::TRAILER
        || *name == header::UPGRADE
        || name.as_str().eq_ignore_ascii_case("keep-alive")
        || name.as_str().eq_ignore_ascii_case("proxy-authenticate")
        || name.as_str().eq_ignore_ascii_case("proxy-authorization")
        || name.as_str().eq_ignore_ascii_case("x-cache")
}
