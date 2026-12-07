// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! The `stpplugin` URI scheme (`http://stpplugin.localhost/<plugin id>/<file>` on Windows).
//! It serves the files of active plugins from memory, only to floating note windows, and only
//! with a Content Security Policy that forbids every network request, frames, workers, forms
//! and plugin navigation. The host page embeds the result in an iframe with
//! `sandbox="allow-scripts"` (no `allow-same-origin`), so plugin code runs in an opaque origin:
//! its requests to the IPC endpoint carry `Origin: null`, which Tauri refuses, and the policy
//! blocks them before that anyway.

use crate::commands::float_note_cmds::is_float_window_label;
use crate::plugin_host::package::is_valid_package_path;
use crate::plugin_host::registry::PluginRuntime;
use std::borrow::Cow;
use tauri::http::{header, Method, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext};

pub const PLUGIN_URI_SCHEME: &str = "stpplugin";

/// Response policy of plugin documents; see the plugin API contract, section 3.
pub const PLUGIN_CONTENT_SECURITY_POLICY: &str = "default-src 'none'; \
script-src http://stpplugin.localhost https://stpplugin.localhost; \
style-src http://stpplugin.localhost https://stpplugin.localhost 'unsafe-inline'; \
img-src http://stpplugin.localhost https://stpplugin.localhost data: blob:; \
font-src http://stpplugin.localhost https://stpplugin.localhost data:; \
connect-src 'none'; media-src 'none'; object-src 'none'; frame-src 'none'; child-src 'none'; \
worker-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; \
frame-ancestors http://tauri.localhost https://tauri.localhost tauri://localhost; \
sandbox allow-scripts";

fn plain_response(status: StatusCode) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::new(Cow::Borrowed(&b""[..]));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

/// Splits `/<plugin id>/<file path>` and validates both parts. The file path is returned in
/// lower case, which is how package files are keyed.
pub fn parse_plugin_request_path(path: &str) -> Option<(String, String)> {
    let trimmed = path.strip_prefix('/')?;
    let (plugin_id, file_path) = trimmed.split_once('/')?;
    if !crate::plugin_host::package::is_valid_manifest_plugin_id(plugin_id)
        || !is_valid_package_path(file_path)
    {
        return None;
    }
    Some((plugin_id.to_string(), file_path.to_ascii_lowercase()))
}

pub fn handle_plugin_request<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    if request.method() != Method::GET {
        return plain_response(StatusCode::METHOD_NOT_ALLOWED);
    }
    if !is_float_window_label(ctx.webview_label()) {
        return plain_response(StatusCode::FORBIDDEN);
    }
    let Some((plugin_id, file_path)) = parse_plugin_request_path(request.uri().path()) else {
        return plain_response(StatusCode::NOT_FOUND);
    };
    let Some(runtime) = ctx.app_handle().try_state::<PluginRuntime>() else {
        return plain_response(StatusCode::NOT_FOUND);
    };
    let Some((mime, bytes)) = runtime.file(&plugin_id, &file_path) else {
        return plain_response(StatusCode::NOT_FOUND);
    };

    let mut response = Response::new(Cow::Owned(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(mime));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_static(PLUGIN_CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_safe_plugin_paths() {
        assert_eq!(
            parse_plugin_request_path("/whiteboard/index.html"),
            Some(("whiteboard".to_string(), "index.html".to_string()))
        );
        assert_eq!(
            parse_plugin_request_path("/whiteboard/Assets/Logo.SVG"),
            Some(("whiteboard".to_string(), "assets/logo.svg".to_string()))
        );
        assert!(parse_plugin_request_path("/whiteboard/../secret.js").is_none());
        assert!(parse_plugin_request_path("/whiteboard/%2e%2e/x.js").is_none());
        assert!(parse_plugin_request_path("/core/index.html").is_none());
        assert!(parse_plugin_request_path("whiteboard/index.html").is_none());
        assert!(parse_plugin_request_path("/whiteboard/").is_none());
        assert!(parse_plugin_request_path("/whiteboard/run.exe").is_none());
    }

    #[test]
    fn policy_blocks_network_and_keeps_the_sandbox() {
        assert!(PLUGIN_CONTENT_SECURITY_POLICY.contains("connect-src 'none'"));
        assert!(PLUGIN_CONTENT_SECURITY_POLICY.contains("default-src 'none'"));
        assert!(PLUGIN_CONTENT_SECURITY_POLICY.ends_with("sandbox allow-scripts"));
        assert!(!PLUGIN_CONTENT_SECURITY_POLICY.contains("allow-same-origin"));
        /* A header value must not contain line breaks */
        assert!(!PLUGIN_CONTENT_SECURITY_POLICY.contains('\n'));
    }
}
