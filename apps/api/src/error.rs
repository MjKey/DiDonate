use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use donate_core::CoreError;
use serde::Serialize;

#[derive(Debug)]
pub enum ApiError {
    BadRequest(&'static str, String),
    Unauthorized(&'static str),
    Forbidden(&'static str),
    NotFound(&'static str),
    Conflict(&'static str, String),
    TooManyRequests,
    ServiceUnavailable(&'static str, String),
    Internal,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
    code: &'static str,
}

impl ApiError {
    pub fn bad_request(code: &'static str, msg: impl Into<String>) -> Self {
        Self::BadRequest(code, msg.into())
    }

    pub fn conflict(code: &'static str, msg: impl Into<String>) -> Self {
        Self::Conflict(code, msg.into())
    }
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        let msg = match err {
            CoreError::EmptyCardNumber => "Введите номер карты",
            CoreError::InvalidCardCharacters => "Номер карты должен содержать только цифры",
            CoreError::InvalidCardLength { .. } => {
                "Проверьте номер карты: обычно в нём от 16 до 19 цифр"
            }
            CoreError::InvalidCardLuhn => {
                "Проверьте точность номера карты — возможно, допущена опечатка"
            }
            CoreError::UnknownBankCode(_) => "Выбран неподдерживаемый банк",
        };
        Self::BadRequest("validation_error", msg.to_owned())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, error) = match self {
            Self::BadRequest(code, msg) => (StatusCode::BAD_REQUEST, code, msg),
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "unauthorized", msg.to_owned()),
            Self::Forbidden(msg) => (StatusCode::FORBIDDEN, "forbidden", msg.to_owned()),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, "not_found", msg.to_owned()),
            Self::Conflict(code, msg) => (StatusCode::CONFLICT, code, msg),
            Self::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Слишком много запросов, попробуйте позже".to_owned(),
            ),
            Self::ServiceUnavailable(code, msg) => (StatusCode::SERVICE_UNAVAILABLE, code, msg),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "Внутренняя ошибка сервера".to_owned(),
            ),
        };

        (status, Json(ErrorBody { error, code })).into_response()
    }
}
