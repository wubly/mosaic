/// Opens `url` in the default browser. Only `https://` is allowed (port of `openExternalHttps`).
pub fn open_https(url: &str) -> bool {
    is_https(url) && open::that_detached(url).is_ok()
}

fn is_https(url: &str) -> bool {
    url.starts_with("https://")
}

#[cfg(test)]
#[path = "../tests/unit/open.rs"]
mod tests;
