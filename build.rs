use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    // Watch the directory so adding or removing the optional file triggers a rebuild.
    println!("cargo:rerun-if-changed=config");

    let uri = match fs::read_to_string("config/mongodb-uri.txt") {
        Ok(uri) if !uri.trim().is_empty() => uri,
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "config/mongodb-uri.txt is empty. Add the MongoDB URI or remove the file.",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(io::Error::new(
                error.kind(),
                format!("Could not read config/mongodb-uri.txt: {error}"),
            ));
        }
    };

    let out_dir = env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Missing OUT_DIR"))?;
    fs::write(PathBuf::from(out_dir).join("mongodb-uri.txt"), uri.trim())
}
