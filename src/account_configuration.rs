//! Account credentials. Never write the URI to application data or logs.
pub(super) fn uri() -> Result<&'static str, String> {
    let embedded = include_str!(concat!(env!("OUT_DIR"), "/mongodb-uri.txt"));
    if embedded.is_empty() {
        return Err("Add config/mongodb-uri.txt and rebuild Tackle.".into());
    }
    Ok(embedded)
}
