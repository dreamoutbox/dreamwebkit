use opendal::raw::PresignedRequest as OpendalPresignedRequest;
use serde::{Deserialize, Serialize};

use crate::error::StorageError;

/// Serialized HTTP request details for a client-side presigned upload or download.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PresignedRequest {
    /// HTTP method the client must send (for example `PUT` or `GET`).
    pub method: String,
    /// Full presigned URL including query signature parameters.
    pub url: String,
    /// Signed HTTP headers the client should attach to the request.
    pub headers: Vec<(String, String)>,
}

impl PresignedRequest {
    pub(crate) fn from_opendal(request: OpendalPresignedRequest) -> Result<Self, StorageError> {
        let method = request.method().as_str().to_owned();
        let url = request.uri().to_string();

        let mut headers = Vec::with_capacity(request.header().len());
        for (name, value) in request.header() {
            let value_str = value.to_str().map_err(|err| {
                StorageError::Presign(format!(
                    "presigned header `{name}` is not valid UTF-8: {err}"
                ))
            })?;
            headers.push((name.as_str().to_owned(), value_str.to_owned()));
        }

        Ok(Self {
            method,
            url,
            headers,
        })
    }
}
