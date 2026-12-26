//! Convert a PDF as if it had been printed: `convert file.pdf output.md`.

use std::{env, fs, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    let [_, input, output] = args.as_slice() else {
        return Err("usage: convert input.pdf output.md".into());
    };
    let title = Path::new(input).file_stem().and_then(|name| name.to_str());
    let data = fs::read(input)?;
    let mode = printer_core::OutputMode::Formatted;
    let document = printer_core::read_print_job(&data, "application/pdf", title, mode)?;
    let folder = Path::new(output).with_extension("images");
    let mut has_pictures = false;
    for (index, picture) in document.pictures().enumerate() {
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(format!("{}.png", index + 1)), picture)?;
        has_pictures = true;
    }
    let folder = folder.file_name().and_then(|name| name.to_str());
    fs::write(output, document.markdown(folder.filter(|_| has_pictures)))?;
    Ok(())
}
