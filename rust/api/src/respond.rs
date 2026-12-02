//! `App\Traits\JsonRespondController`: JSON responses with a status, and Monica's API errors with
//! the error codes of `config/api.php`.

use laravel::http::Response;
use serde::Serialize;
use serde_json::Value;

/// The message of an API error code, as `config('api.error_codes.<code>')` gives it.
pub fn error_message(code: u16) -> Option<&'static str> {
    Some(match code {
        30 => "The limit parameter is too big",
        31 => "The resource has not been found",
        32 => "Error while trying to save the data",
        33 => "Too many parameters",
        34 => "Too many attempts, please slow down the request",
        35 => "This email address is already taken",
        36 => "You can't set a partner or a child to a partial contact",
        37 => "Problems parsing JSON",
        38 => "Date should be in the future",
        39 => "The sorting criteria is invalid",
        40 => "Invalid query",
        41 => "Invalid parameters.",
        42 => "Not authorized",
        _ => return None,
    })
}

/// The status and error code of the next response, as the trait's properties hold them: `200`
/// and no error code until set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Responder {
    status: u16,
    error_code: Option<u16>,
}

impl Default for Responder {
    fn default() -> Self {
        Self {
            status: 200,
            error_code: None,
        }
    }
}

impl Responder {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn http_status_code(&self) -> u16 {
        self.status
    }

    #[must_use]
    pub const fn set_http_status_code(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    pub const fn error_code(&self) -> Option<u16> {
        self.error_code
    }

    #[must_use]
    pub const fn set_error_code(mut self, code: u16) -> Self {
        self.error_code = Some(code);
        self
    }

    /// `respond($data)`: `data` as JSON with the status.
    pub fn respond(&self, data: &impl Serialize) -> Response {
        crate::json::response(self.status, data)
    }

    /// `respondWithError($message)`: `{"error":{"message","error_code"}}` with the status. A
    /// `None` message is the error code's message. `message` is a string, or a list of
    /// strings for validation errors.
    pub fn respond_with_error(&self, message: Option<Value>) -> Response {
        let message = message.unwrap_or_else(|| {
            self.error_code
                .and_then(error_message)
                .map_or(Value::Null, Value::from)
        });
        // Structs, not `json!`, so the key order holds without serde_json's `preserve_order`.
        #[derive(Serialize)]
        struct Body {
            error: Error,
        }
        #[derive(Serialize)]
        struct Error {
            message: Value,
            error_code: Option<u16>,
        }

        self.respond(&Body {
            error: Error {
                message,
                error_code: self.error_code,
            },
        })
    }

    /// `respondNotFound()`: 404, error 31.
    pub fn respond_not_found(self) -> Response {
        self.set_http_status_code(404)
            .set_error_code(31)
            .respond_with_error(None)
    }

    /// `respondValidatorFailed($validator)`: 422, error 32, with every validation message.
    pub fn respond_validator_failed(self, messages: Vec<String>) -> Response {
        self.set_http_status_code(422)
            .set_error_code(32)
            .respond_with_error(Some(Value::from(messages)))
    }

    /// `respondNotTheRightParameters($message)`: 500, error 33.
    pub fn respond_not_the_right_parameters(self, message: Option<&str>) -> Response {
        self.set_http_status_code(500)
            .set_error_code(33)
            .respond_with_error(message.map(Value::from))
    }

    /// `respondInvalidQuery($message)`: 500, error 40.
    pub fn respond_invalid_query(self, message: Option<&str>) -> Response {
        self.set_http_status_code(500)
            .set_error_code(40)
            .respond_with_error(message.map(Value::from))
    }

    /// `respondInvalidParameters($message)`: 422, error 41.
    pub fn respond_invalid_parameters(self, message: Option<&str>) -> Response {
        self.set_http_status_code(422)
            .set_error_code(41)
            .respond_with_error(message.map(Value::from))
    }

    /// `respondUnauthorized($message)`: 401, error 42.
    pub fn respond_unauthorized(self, message: Option<&str>) -> Response {
        self.set_http_status_code(401)
            .set_error_code(42)
            .respond_with_error(message.map(Value::from))
    }

    /// `respondObjectDeleted($id)`: `{"deleted":true,"id":<id>}`.
    pub fn respond_object_deleted(&self, id: u64) -> Response {
        #[derive(Serialize)]
        struct Deleted {
            deleted: bool,
            id: u64,
        }

        self.respond(&Deleted { deleted: true, id })
    }
}
