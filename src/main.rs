use std::{env, fs::{File, remove_file}, path::Path};

mod reader;
mod page;
mod sqlite;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() <= 2 {
        panic!("Please specify database and index path.");
    }

    if Path::new("wikipedia-links.sqlite").exists() {
        let _ = remove_file("wikipedia-links.sqlite");
    }

    let sqlite = sqlite::sqlite_init().unwrap();
    sqlite.execute("CREATE TABLE links_raw (title TEXT, id TEXT, links TEXT);").unwrap();
    drop(sqlite);
    
    let dump_path = &args[1];
    let index_path = &args[2];

    println!("Reading {}", dump_path);
    reader::read_dump(dump_path, index_path);
}
 