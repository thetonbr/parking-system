use utoipa::OpenApi;

use crate::web::{
    dto::*,
    handlers::{get_plate_status, get_spot_status, get_revenue, webhook_handler, health_check},
};

/// OpenAPI documentation structure
#[derive(OpenApi)]
#[openapi(
    paths(
        get_plate_status,
        get_spot_status,
        get_revenue,
        webhook_handler,
        health_check,
    ),
    components(
        schemas(
            // Request DTOs
            PlateStatusRequest,
            SpotStatusRequest,
            RevenueRequest,
            WebhookRequest,
            
            // Response DTOs
            PlateStatusResponse,
            SpotStatusResponse,
            RevenueResponse,
            HealthResponse,
            
            // Nested DTOs
            SessionResponseDto,
            SectorStatusResponseDto,
            SectorRevenueResponseDto,
            DatabaseHealthDto,
            ExternalApiHealthDto,
            
            // Common DTOs
            ApiResponse<PlateStatusResponse>,
            ApiResponse<SpotStatusResponse>,
            ApiResponse<RevenueResponse>,
            ResponseMetadata,
            ErrorResponse,
        )
    ),
    tags(
        (name = "Parking", description = "Parking management endpoints"),
        (name = "Analytics", description = "Analytics and reporting endpoints"),
        (name = "Webhooks", description = "Webhook processing endpoints"),
        (name = "System", description = "System health and monitoring endpoints")
    ),
    info(
        title = "Parking System API",
        version = "1.0.0",
        description = "A comprehensive parking management system API built with Rust and Axum",
        contact(
            name = "API Support",
            url = "https://github.com/parking-system/support",
            email = "api-support@parking-system.com"
        ),
        license(
            name = "MIT",
            url = "https://opensource.org/licenses/MIT"
        )
    ),
    servers(
        (url = "http://localhost:3000", description = "Local development server"),
        (url = "https://api.parking-system.com", description = "Production server")
    ),
    external_docs(
        url = "https://docs.parking-system.com",
        description = "Find more info about the Parking System here"
    )
)]
pub struct ApiDoc;

/// Create OpenAPI documentation
pub fn create_openapi_docs() -> utoipa::openapi::OpenApi {
    ApiDoc::openapi()
}

/// Add custom OpenAPI extensions and security schemes
pub fn create_extended_openapi_docs() -> utoipa::openapi::OpenApi {
    use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
    use std::collections::BTreeMap;

    let mut openapi = ApiDoc::openapi();
    
    // Add API key security scheme for webhooks
    let mut security_schemes = BTreeMap::new();
    security_schemes.insert(
        "webhook_signature".to_string(),
        SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-Webhook-Signature")))
    );
    
    // Add rate limiting information to the info section
    if let Some(info) = openapi.info.as_mut() {
        info.description = Some(format!(
            "{}

## Rate Limiting

The API implements rate limiting to ensure fair usage:

- **General API endpoints**: 100 requests per second with burst up to 200
- **Webhook endpoints**: 10 requests per second with burst up to 50

Rate limit information is returned in response headers:
- `X-RateLimit-Limit`: Maximum number of requests per window
- `X-RateLimit-Remaining`: Number of requests remaining in current window
- `X-RateLimit-Reset`: Time when the rate limit window resets

## Error Handling

All errors follow RFC 7807 Problem Details for HTTP APIs format:

```json
{{
  \"type\": \"https://tools.ietf.org/html/rfc7231#section-6.5.1\",
  \"title\": \"Validation Error\",
  \"status\": 400,
  \"detail\": \"The request contains invalid data\",
  \"instance\": \"/api/v1/plate-status\",
  \"errors\": {{
    \"license_plate\": [\"License plate must be 1-10 characters\"]
  }}
}}
```

## Webhook Security

Webhook requests should include a signature header for verification:
- Header: `X-Webhook-Signature`
- Format: `sha256=<hmac_sha256_hash>`

## Request/Response Format

All API responses are wrapped in a standard format:

```json
{{
  \"success\": true,
  \"data\": {{ /* response data */ }},
  \"timestamp\": \"2025-01-15T10:30:00Z\",
  \"metadata\": {{
    \"request_id\": \"uuid\",
    \"processing_time_ms\": 150
  }}
}}
```
            ",
            info.description.as_deref().unwrap_or("")
        ));
    }

    // Add security schemes to components
    if let Some(components) = openapi.components.as_mut() {
        components.security_schemes = security_schemes;
    }

    openapi
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openapi_generation() {
        let openapi = create_openapi_docs();
        assert_eq!(openapi.info.title, "Parking System API");
        assert_eq!(openapi.info.version, "1.0.0");
        
        // Check that we have the expected paths
        let paths = openapi.paths.paths;
        assert!(paths.contains_key("/api/v1/plate-status"));
        assert!(paths.contains_key("/api/v1/spot-status"));
        assert!(paths.contains_key("/api/v1/revenue"));
        assert!(paths.contains_key("/webhook"));
        assert!(paths.contains_key("/health"));
    }

    #[test]
    fn test_extended_openapi_generation() {
        let openapi = create_extended_openapi_docs();
        
        // Check that description was extended
        assert!(openapi.info.description.is_some());
        let description = openapi.info.description.unwrap();
        assert!(description.contains("Rate Limiting"));
        assert!(description.contains("Error Handling"));
        assert!(description.contains("Webhook Security"));
        
        // Check security schemes were added
        if let Some(components) = &openapi.components {
            assert!(components.security_schemes.contains_key("webhook_signature"));
        }
    }
}