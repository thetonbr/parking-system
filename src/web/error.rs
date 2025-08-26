use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use std::collections::HashMap;
use tracing::error;
use crate::application::traits::ApplicationError;
use crate::web::dto::ErrorResponse;

/// Web layer specific errors
#[derive(Debug, thiserror::Error)]
pub enum WebError {
    #[error("Validation error: {message}")]
    Validation { 
        message: String, 
        errors: Option<serde_json::Value> 
    },
    
    #[error("Application error: {0}")]
    Application(#[from] ApplicationError),
    
    #[error("Rate limit exceeded")]
    RateLimit,
    
    #[error("Request timeout")]
    Timeout,
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    
    #[error("Invalid request format: {0}")]
    InvalidFormat(String),
    
    #[error("Missing required header: {0}")]
    MissingHeader(String),
    
    #[error("Invalid date format: {0}")]
    InvalidDate(String),
    
    #[error("Internal server error")]
    Internal(String),
}

impl WebError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
            errors: None,
        }
    }

    pub fn validation_with_errors(message: impl Into<String>, errors: serde_json::Value) -> Self {
        Self::Validation {
            message: message.into(),
            errors: Some(errors),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }
}

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        let (status, error_response) = match self {
            WebError::Validation { message, errors } => {
                let error_response = if let Some(validation_errors) = errors {
                    ErrorResponse::validation_error(&message, "/api/v1", validation_errors)
                } else {
                    ErrorResponse::new(400, "Validation Error", &message, "/api/v1")
                };
                (StatusCode::BAD_REQUEST, error_response)
            }
            
            WebError::Application(app_error) => {
                let (status, title, detail) = match app_error {
                    ApplicationError::Validation(msg) => {
                        (StatusCode::BAD_REQUEST, "Validation Error", msg)
                    }
                    ApplicationError::NotFound(msg) => {
                        (StatusCode::NOT_FOUND, "Not Found", msg)
                    }
                    ApplicationError::Conflict(msg) => {
                        (StatusCode::CONFLICT, "Conflict", msg)
                    }
                    ApplicationError::Authorization(msg) => {
                        (StatusCode::UNAUTHORIZED, "Authorization Error", msg)
                    }
                    ApplicationError::ExternalService(msg) => {
                        (StatusCode::BAD_GATEWAY, "External Service Error", msg)
                    }
                    ApplicationError::Database(msg) => {
                        error!("Database error: {}", msg);
                        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error", 
                         "A database error occurred".to_string())
                    }
                    ApplicationError::Transaction(msg) => {
                        error!("Transaction error: {}", msg);
                        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error", 
                         "A transaction error occurred".to_string())
                    }
                    ApplicationError::Infrastructure(msg) => {
                        error!("Infrastructure error: {}", msg);
                        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error", 
                         "An infrastructure error occurred".to_string())
                    }
                    ApplicationError::Domain(domain_error) => {
                        (StatusCode::BAD_REQUEST, "Domain Error", domain_error.to_string())
                    }
                    ApplicationError::Internal(msg) => {
                        error!("Internal application error: {}", msg);
                        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error", 
                         "An internal error occurred".to_string())
                    }
                    ApplicationError::Timeout(msg) => {
                        (StatusCode::REQUEST_TIMEOUT, "Request Timeout", msg)
                    }
                };
                
                let error_response = ErrorResponse::new(
                    status.as_u16(),
                    title,
                    &detail,
                    "/api/v1"
                );
                
                (status, error_response)
            }
            
            WebError::RateLimit => {
                (StatusCode::TOO_MANY_REQUESTS, ErrorResponse::rate_limit_exceeded("/api/v1"))
            }
            
            WebError::Timeout => {
                let error_response = ErrorResponse::new(
                    408,
                    "Request Timeout",
                    "The request timed out",
                    "/api/v1"
                );
                (StatusCode::REQUEST_TIMEOUT, error_response)
            }
            
            WebError::Serialization(err) => {
                let error_response = ErrorResponse::new(
                    400,
                    "Serialization Error",
                    &format!("Failed to serialize/deserialize data: {}", err),
                    "/api/v1"
                );
                (StatusCode::BAD_REQUEST, error_response)
            }
            
            WebError::InvalidFormat(msg) => {
                let error_response = ErrorResponse::new(
                    400,
                    "Invalid Format",
                    &msg,
                    "/api/v1"
                );
                (StatusCode::BAD_REQUEST, error_response)
            }
            
            WebError::MissingHeader(header) => {
                let error_response = ErrorResponse::new(
                    400,
                    "Missing Header",
                    &format!("Required header '{}' is missing", header),
                    "/api/v1"
                );
                (StatusCode::BAD_REQUEST, error_response)
            }
            
            WebError::InvalidDate(msg) => {
                let error_response = ErrorResponse::new(
                    400,
                    "Invalid Date",
                    &msg,
                    "/api/v1"
                );
                (StatusCode::BAD_REQUEST, error_response)
            }
            
            WebError::Internal(msg) => {
                error!("Internal web error: {}", msg);
                (StatusCode::INTERNAL_SERVER_ERROR, ErrorResponse::internal_error("/api/v1"))
            }
        };

        (status, Json(error_response)).into_response()
    }
}

/// Helper function to create validation error details from validator errors
pub fn validation_errors_to_json(errors: &validator::ValidationErrors) -> serde_json::Value {
    let mut error_map = HashMap::new();
    
    for (field, field_errors) in errors.field_errors() {
        let messages: Vec<String> = field_errors
            .iter()
            .map(|error| {
                error.message
                    .as_ref()
                    .map(|cow| cow.to_string())
                    .unwrap_or_else(|| format!("Invalid value for field '{}'", field))
            })
            .collect();
        error_map.insert(field, messages);
    }
    
    serde_json::to_value(error_map).unwrap_or_else(|_| serde_json::json!({}))
}

/// Result type alias for web operations
pub type WebResult<T> = Result<T, WebError>;