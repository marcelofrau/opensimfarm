use std::error::Error;
use std::fs;
use std::path::Path;

use sf3k_io::{HEADER_LEN, assemble, load, parse_meta, parse_replay, save, verify_replay};
use sf3k_sim::{
    CellCoord, CornStage, FieldBounds, START_FARM_SIZE, SimCommand, SimEvent, TICKS_PER_DAY,
    TerrainStyle, WorldGen, WorldState, crop_catalog, step,
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        println!("sf3k-cli - SimFarm 3000 headless tools");
        println!(
            "commands: info <file.sfarm> | verify <file.sfarm> | unpack <file.sfarm> <dir> | pack <dir> <file.sfarm>"
        );
        println!("          new <file.sfarm> [--climate temperate|arid|northern|humid]");
        println!("          simulate --days <count> [--seed <seed>]");
        println!("          corn-demo");
        println!("          crops");
        println!("          replay <initial.sfarm> <orders.yaml>");
        return Ok(());
    };

    match command.as_str() {
        "new" => match args.as_slice() {
            [_, path] => new(path, sf3k_sim::Climate::default()),
            [_, path, flag, climate] if flag == "--climate" => new(
                path,
                match climate.as_str() {
                    "temperate" => sf3k_sim::Climate::Temperate,
                    "arid" => sf3k_sim::Climate::Arid,
                    "northern" => sf3k_sim::Climate::Northern,
                    "humid" => sf3k_sim::Climate::Humid,
                    _ => return Err(format!("unknown climate: {climate}").into()),
                },
            ),
            _ => Err("usage: new <file.sfarm> [--climate temperate|arid|northern|humid]".into()),
        },
        "simulate" => simulate(&args[1..]),
        "corn-demo" if args.len() == 1 => corn_demo(),
        "crops" if args.len() == 1 => {
            for crop in crop_catalog() {
                let balance = &crop.balance;
                println!(
                    "{}: {} ({:?}) | seed ${} | base {} F | weekly heat {} | moisture {} | harvest {} units at ${}/unit",
                    crop.id,
                    crop.name,
                    crop.lifecycle,
                    balance.seed_price,
                    balance.base_temperature_f,
                    balance.weekly_heat_min,
                    balance.moisture_min,
                    balance.harvest_units,
                    balance.unit_price,
                );
            }
            Ok(())
        }
        "replay" => match args.as_slice() {
            [_, initial, orders] => replay(initial, orders),
            _ => Err("usage: replay <initial.sfarm> <orders.yaml>".into()),
        },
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

fn replay(initial: &str, orders: &str) -> Result<(), Box<dyn Error>> {
    let (_, world) = load(&fs::read(initial)?)?;
    let replay = parse_replay(&fs::read_to_string(orders)?)?;
    let world = verify_replay(&world, &replay)?;
    println!(
        "replay: ok\ncheckpoint: {}\ntick: {}\ncash: {}",
        replay.checkpoint_tick, world.tick, world.cash
    );
    println!("state_hash: {}", display_hash(&world));
    Ok(())
}

fn corn_demo() -> Result<(), Box<dyn Error>> {
    let mut world = WorldGen {
        seed: 1,
        style: TerrainStyle::Rolling,
    }
    .generate();
    world.cash = 100;
    let x = (world.width - START_FARM_SIZE) / 2 + START_FARM_SIZE / 2;
    let y = (world.height - START_FARM_SIZE) / 2 + START_FARM_SIZE / 2;
    let bounds = FieldBounds::standard_plot(CellCoord::new(x, y).to_plot());
    let SimEvent::FieldCreated { id: field, .. } =
        apply(&mut world, SimCommand::CreateField { bounds })?
    else {
        return Err("expected a registered field".into());
    };
    world.advance_ticks(140 * TICKS_PER_DAY);
    apply(&mut world, SimCommand::BuyCornSeed)?;
    apply(&mut world, SimCommand::PlantCorn { field })?;
    println!("Planted: field {field}, cash {}", world.cash);
    let mut previous = world.corn_stage(field);
    for week in 1..=12 {
        world.advance_ticks(7 * TICKS_PER_DAY);
        let stage = world.corn_stage(field);
        if stage != previous {
            println!("Week {week}: {:?}", stage.ok_or("crop disappeared")?);
            previous = stage;
        }
        if stage == Some(CornStage::Ripe) {
            break;
        }
    }
    let SimEvent::CornStored { units, .. } = apply(&mut world, SimCommand::HarvestCorn { field })?
    else {
        return Err("expected corn in storage".into());
    };
    println!("Stored: {units} units");
    apply(&mut world, SimCommand::SellCorn { units })?;
    println!("Sold: {units} units, cash {}", world.cash);
    Ok(())
}

fn apply(world: &mut WorldState, command: SimCommand) -> Result<SimEvent, Box<dyn Error>> {
    match step(world, &[command]).pop() {
        Some(SimEvent::CommandRejected { reason }) => {
            Err(format!("command rejected: {reason:?}").into())
        }
        Some(event) => Ok(event),
        None => Err("expected a command result".into()),
    }
}

fn simulate(args: &[String]) -> Result<(), Box<dyn Error>> {
    let mut days = None;
    let mut seed = None;
    let (pairs, remainder) = args.as_chunks::<2>();
    for pair in pairs {
        match pair[0].as_str() {
            "--days" if days.is_none() => days = Some(pair[1].parse::<u64>()?),
            "--seed" if seed.is_none() => seed = Some(pair[1].parse::<u64>()?),
            other => return Err(format!("invalid or repeated argument: {other}").into()),
        }
    }
    let days = days
        .filter(|_| remainder.is_empty())
        .ok_or("usage: simulate --days <count> [--seed <seed>]")?;
    let ticks = days
        .checked_mul(TICKS_PER_DAY)
        .ok_or("day count exceeds the clock range")?;
    let seed = seed.unwrap_or(1);
    let mut world = WorldGen {
        seed,
        style: TerrainStyle::Rolling,
    }
    .generate();
    world.advance_ticks(ticks);
    let date = world.date();
    println!(
        "seed: {seed}\ntick: {}\nyear: {}\nmonth: {}\nweek: {}\nday: {}",
        world.tick, date.year, date.month, date.week_of_month, date.day_of_week
    );
    println!("state_hash: {}", display_hash(&world));
    Ok(())
}

fn display_hash(world: &WorldState) -> String {
    world
        .state_hash()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn new(path: &str, climate: sf3k_sim::Climate) -> Result<(), Box<dyn Error>> {
    let world = WorldGen {
        seed: 1,
        style: TerrainStyle::Rolling,
    }
    .generate_in_climate(climate);
    fs::write(path, save(&world)?)?;
    println!("new: {path}");
    Ok(())
}

fn info(path: &str) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(path)?;
    let (meta, world) = load(&bytes)?;
    println!("format_version: {}", meta.format_version);
    println!("seed: {}", meta.seed);
    println!("tick: {}", meta.tick);
    println!("grid: {}x{}", meta.width, meta.height);
    println!("climate: {:?}", world.climate());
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
    load(&bytes)?;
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
    load(&bytes)?;
    fs::write(file, bytes)?;
    println!("pack: {}", Path::new(file).display());
    Ok(())
}
