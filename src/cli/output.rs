use anyhow::Result;
use serde::Serialize;

/// Print a value as JSON, pretty-printed if requested.
pub fn print_json<T: Serialize + ?Sized>(value: &T, pretty: bool) -> Result<()> {
    let text = if pretty {
        serde_json::to_string_pretty(value)?
    } else {
        serde_json::to_string(value)?
    };
    println!("{text}");
    Ok(())
}

/// Print `ok` after a successful write.
pub fn ok() -> Result<()> {
    println!("ok");
    Ok(())
}
