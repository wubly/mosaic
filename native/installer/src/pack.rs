//! `mosaic-pack <stub> <payload> <out>`: builds the setup file from the installer stub
//! (`mosaic-setup.exe`) and the app (`mosaic.exe`). See payload.rs for the layout.

#[allow(dead_code)]
mod payload;

use std::fs::File;
use std::io::{self, BufWriter, Seek, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [stub, app, out] = args.as_slice() else {
        eprintln!("usage: mosaic-pack <mosaic-setup.exe> <mosaic.exe> <out-setup.exe>");
        return ExitCode::from(2);
    };
    match pack(stub, app, out) {
        Ok(t) => {
            println!(
                "{out}: stub {} KiB, app {} KiB -> {} KiB",
                t.stub_len / 1024,
                t.unpacked_len / 1024,
                t.packed_len / 1024
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("mosaic-pack: {e}");
            ExitCode::FAILURE
        }
    }
}

fn pack(stub: &str, app: &str, out: &str) -> io::Result<payload::Trailer> {
    let mut stub_file = File::open(stub)?;
    if payload::Trailer::read(&mut stub_file)?.is_some() {
        return Err(io::Error::other(format!("{stub} already has a payload")));
    }
    stub_file.rewind()?;
    let mut app_file = File::open(app)?;
    let unpacked_len = app_file.metadata()?.len();

    let mut w = BufWriter::new(File::create(out)?);
    let stub_len = io::copy(&mut stub_file, &mut w)?;
    let mut enc = zstd::stream::Encoder::new(&mut w, 19)?;
    // A window as large as the binary finds the repeats across it (wgpu, webview, ...).
    enc.long_distance_matching(true)?;
    enc.window_log(27)?;
    enc.include_checksum(true)?;
    io::copy(&mut app_file, &mut enc)?;
    enc.finish()?;
    let total = w.stream_position()?;
    let trailer = payload::Trailer {
        stub_len,
        packed_len: total - stub_len,
        unpacked_len,
    };
    w.write_all(&trailer.encode())?;
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(trailer)
}
