use std::sync::LazyLock;
use std::sync::Mutex;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Env-var-based tests must run sequentially to avoid races.
static ENV_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

/// Test that OpenRouter inference correctly parses (x, y) from response.
#[tokio::test]
async fn test_openrouter_locate_element() {
    let _guard = ENV_LOCK.lock().unwrap();
    let mock_server = MockServer::start().await;

    let response_body = serde_json::json!({
        "choices": [{
            "message": {
                "content": "(643, 347)"
            }
        }],
        "usage": {
            "prompt_tokens": 1200,
            "completion_tokens": 10
        }
    });

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response_body))
        .mount(&mock_server)
        .await;

    unsafe {
        std::env::set_var("TESTX_API_KEY", "test-key");
        std::env::set_var("TESTX_API_URL", format!("{}/v1/chat/completions", mock_server.uri()));
        std::env::set_var("TESTX_PROVIDER", "openrouter");
    }

    let cfg = testx::config::Config::load(None, false).unwrap();
    let png_bytes = tiny_png();
    let result = testx::inference::locate_element(&cfg, &png_bytes, "the Sign In button").await.unwrap();

    assert_eq!(result.coords, Some((643, 347)));
    assert!(result.raw_response.contains("643"));
    assert!(result.cost > 0.0);

    unsafe {
        std::env::remove_var("TESTX_API_KEY");
        std::env::remove_var("TESTX_API_URL");
        std::env::remove_var("TESTX_PROVIDER");
    }
}

/// Test that verify_element parses yes/no from response.
#[tokio::test]
async fn test_openrouter_verify_element() {
    let _guard = ENV_LOCK.lock().unwrap();
    let mock_server = MockServer::start().await;

    let response_body = serde_json::json!({
        "choices": [{
            "message": {
                "content": "Yes, I can see the dashboard with a list of DAGs."
            }
        }],
        "usage": {
            "prompt_tokens": 1200,
            "completion_tokens": 20
        }
    });

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response_body))
        .mount(&mock_server)
        .await;

    unsafe {
        std::env::set_var("TESTX_API_KEY", "test-key");
        std::env::set_var("TESTX_API_URL", format!("{}/v1/chat/completions", mock_server.uri()));
        std::env::set_var("TESTX_PROVIDER", "openrouter");
    }

    let cfg = testx::config::Config::load(None, false).unwrap();
    let png_bytes = tiny_png();
    let (found, response) = testx::inference::verify_element(&cfg, &png_bytes, "the dashboard").await.unwrap();

    assert!(found);
    assert!(response.contains("DAGs"));

    unsafe {
        std::env::remove_var("TESTX_API_KEY");
        std::env::remove_var("TESTX_API_URL");
        std::env::remove_var("TESTX_PROVIDER");
    }
}

/// Test OpenRouter returns error on 401.
#[tokio::test]
async fn test_openrouter_auth_error() {
    let _guard = ENV_LOCK.lock().unwrap();
    let mock_server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
        .mount(&mock_server)
        .await;

    unsafe {
        std::env::set_var("TESTX_API_KEY", "bad-key");
        std::env::set_var("TESTX_API_URL", format!("{}/v1/chat/completions", mock_server.uri()));
        std::env::set_var("TESTX_PROVIDER", "openrouter");
    }

    let cfg = testx::config::Config::load(None, false).unwrap();
    let png_bytes = tiny_png();
    let result = testx::inference::locate_element(&cfg, &png_bytes, "button").await;

    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("401"));

    unsafe {
        std::env::remove_var("TESTX_API_KEY");
        std::env::remove_var("TESTX_API_URL");
        std::env::remove_var("TESTX_PROVIDER");
    }
}

/// Minimal valid PNG (1x1 white pixel).
fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,
        0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
        0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
        0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41,
        0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
        0x00, 0x00, 0x02, 0x00, 0x01, 0xE2, 0x21, 0xBC,
        0x33, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
        0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}
