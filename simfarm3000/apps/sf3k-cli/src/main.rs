use std::error::Error;
use std::fs;
use std::path::Path;

use sf3k_io::{assemble, load, parse_meta, save, HEADER_LEN};
use sf3k_sim::{TerrainStyle, WorldGen};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        println!("sf3k-cli - SimFarm 3000 headless tools");
        println!("commands: info <file.sfarm> | verify <file.sfarm> | unpack <file.sfarm> <dir> | pack <dir> <file.sfarm>");
        return Ok(());
    };

    match command.as_str() {
        "new" => new(args.get(1).ok_or("usage: new <file.sfarm>")?),
        "info" => info(args.get(1).ok_or("usage: info <file.sfarm>")?),
        "verify" => verify(args.get(1).ok_or("usage: verify <file.sfarm>")?),
        "unpack" => unpack(
            args.get(1).ok_or("usage: unpack <file.sfarm> <dir>")?,
            args.get(2).ok_or("usage: unpack <file.sfarm> <dir>")?,
        ),
        "pack" => pack(
            args.get(1).ok_or("usage: pack <dir> <file.sfarm>")?,
            args.get(2).ok_or("usage: pack <dir> <file.sfarm>")?,
        ),
        other => Err(format!("unknown command: {other}").into()),
    }
}

fn new(path: &str) -> Result<(), Box<dyn Error>> {
    let world = WorldGen {
        seed: 1,
        style: TerrainStyle::Rolling,
    }
    .generate();
    fs::write(path, save(&world)?)?;
    println!("new: {path}");
    Ok(())
}

fn info(path: &str) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(path)?;
    let (meta, _) = load(&bytes)?;
    println!("format_version: {}", meta.format_version);
    println!("seed: {}", meta.seed);
    println!("tick: {}", meta.tick);
    println!("grid: {}x{}", meta.width, meta.height);
    println!("cash: {}", meta.cash);
    println!("blob_hash: {}", meta.blob_hash);
    println!("hash_ok: true");
    Ok(())
}

fn verify(path: &str) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(path)?;
    let (_, world) = load(&bytes)?;
    let resaved = save(&world)?;
    if resaved == bytes {
        println!("verify: ok");
        Ok(())
    } else {
        Err("verify: re-save differs from original bytes".into())
    }
}

fn unpack(file: &str, dir: &str) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(file)?;
    let yaml_len = u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
    let yaml = &bytes[HEADER_LEN..HEADER_LEN + yaml_len];
    let blob = &bytes[HEADER_LEN + yaml_len..];
    fs::create_dir_all(dir)?;
    fs::write(Path::new(dir).join("meta.yaml"), yaml)?;
    fs::write(Path::new(dir).join("state.bin"), blob)?;
    println!("unpack: {}", Path::new(dir).display());
    Ok(())
}

fn pack(dir: &str, file: &str) -> Result<(), Box<dyn Error>> {
    let yaml = fs::read_to_string(Path::new(dir).join("meta.yaml"))?;
    let blob = fs::read(Path::new(dir).join("state.bin"))?;
    let meta = parse_meta(&yaml)?;
    let bytes = assemble(&meta, &blob)?;
    fs::write(file, bytes)?;
    println!("pack: {}", Path::new(file).display());
    Ok(())
}
