pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub fn sanitize(name: &str) -> String {
    name.replace('/', "-")
}

pub fn path_str(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
