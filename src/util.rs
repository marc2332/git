use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn emit_cd(p: &Path) {
    println!("{}", p.display());
}

pub fn emit_cd_unless_still(p: &Path, still: bool) {
    if still {
        info(format!("📍 {}", p.display()));
    } else {
        emit_cd(p);
    }
}

pub fn info(msg: impl AsRef<str>) {
    eprintln!("{}", msg.as_ref());
}

pub fn sanitize(name: &str) -> String {
    name.replace('/', "-")
}

pub fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
