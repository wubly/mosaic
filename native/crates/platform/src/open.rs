/// Opens `url` in the default browser. Only `https://` is allowed (port of `openExternalHttps`).
pub fn open_https(url: &str) -> bool {
    is_https(url) && open::that_detached(url).is_ok()
}

/// Opens a folder of ours in the file manager.
pub fn open_folder(path: &std::path::Path) -> bool {
    path.is_dir() && open::that_detached(path).is_ok()
}

fn is_https(url: &str) -> bool {
    url.starts_with("https://")
}

#[cfg(test)]
#[path = "../tests/unit/open.rs"]
mod tests;
