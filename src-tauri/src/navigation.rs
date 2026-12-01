//! The window stays in the app (design 007, E8). A web view goes wherever it is sent: a link
//! or a file dropped on it that nobody took, a redirect, a script. The app has exactly one
//! page; every other navigation is refused here – whatever the window did or did not catch.

use url::Url;

/// `url` is the app itself: its page in a package (`tauri://localhost`, on Windows and
/// Android `http(s)://tauri.localhost`) or – only when `dev_url` is given – the dev server.
pub fn stays_in_app(url: &Url, dev_url: Option<&Url>) -> bool {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) | ("http" | "https", Some("tauri.localhost"), None) => {
            true
        }
        _ => dev_url.is_some_and(|dev| {
            matches!(dev.scheme(), "http" | "https") && url.origin() == dev.origin()
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stays(url: &str, dev: Option<&str>) -> bool {
        let dev = dev.map(|d| Url::parse(d).unwrap());
        stays_in_app(&Url::parse(url).unwrap(), dev.as_ref())
    }

    #[test]
    fn the_app_may_load_itself() {
        for url in [
            "tauri://localhost",
            "tauri://localhost/",
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "https://tauri.localhost/index.html#x",
        ] {
            assert!(stays(url, None), "{url}");
        }
        let dev = Some("http://localhost:1421");
        for url in [
            "http://localhost:1421/",
            "http://localhost:1421/index.html?x=1",
        ] {
            assert!(stays(url, dev), "{url}");
        }
    }

    #[test]
    fn nothing_else_is_ever_loaded_into_the_window() {
        let dev = Some("http://localhost:1421");
        for url in [
            "https://www.youtube.com/watch?v=abc",
            "http://example.com/",
            "file:///etc/passwd",
            "file:///Users/someone/video.mp4",
            "javascript:alert(1)",
            "data:text/html,<h1>x</h1>",
            "about:blank",
            "blob:tauri://localhost/1b2c",
            "knslide://localhost/abc",
            // looks like the app, is not
            "tauri://evil.example/",
            "tauri://localhost.evil.example/",
            "https://tauri.localhost.evil.example/",
            "https://evil.example/tauri.localhost",
            "https://tauri.localhost@evil.example/",
            "https://tauri.localhost:8443/",
            "ftp://tauri.localhost/",
            // the dev server: another port, another host, another scheme
            "http://localhost:1420/",
            "http://localhost/",
            "https://localhost:1421/",
            "http://127.0.0.1:1421/",
            "http://localhost.evil.example:1421/",
        ] {
            assert!(!stays(url, dev), "{url}");
        }
        // in a package there is no dev server
        assert!(!stays("http://localhost:1421/", None));
    }
}
