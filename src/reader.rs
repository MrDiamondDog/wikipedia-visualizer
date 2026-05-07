use xml::EventReader;
use xml::reader::XmlEvent;
use bzip2::read::BzDecoder;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{thread, vec};
use std::io::Error;
use regex::Regex;
use lazy_static::lazy_static;
use filenamify::filenamify;

use crate::page::Page;
use crate::sqlite;


lazy_static! {
    static ref link_re: Regex = Regex::new(r"\[\[:?([a-zA-Z]*:)?(.*?)((\||#).*?)?\]\]").unwrap();
}

// pub fn read_until(reader: &mut BzDecoder<BufReader<File>>, text: &[u8]) -> Result<String, Error> {
//     let start = Instant::now();

//     let mut buf: Vec<u8> = vec![];
//     let mut bytes = [0; 1];

//     loop {
//         match reader.read(&mut bytes) {
//             Ok(0) => break,
//             Ok(_) => {
//                 buf.append(&mut bytes.to_vec());
//             }
//             Err(ref e) if e.kind() == ErrorKind::Interrupted => continue,
//             Err(e) => panic!("{:?}", e),
//         };

//         if buf.ends_with(text) {
//             break;
//         }
//     }

//     println!("{} bytes in {}ms", buf.len(), start.elapsed().as_millis());

//     return Ok(unsafe { String::from_utf8_unchecked(buf) });
// }

// pub fn read_dump(file_path: &String) {
//     let file = File::open(file_path).unwrap_or_else(|_| panic!("Could not find file {}", file_path));
//     let mut reader: BzDecoder<BufReader<File>> = BzDecoder::new(BufReader::new(file));

//     let _ = read_until(&mut reader, b"</siteinfo>");

//     let mut total_pages: usize = 0;
//     let start = Instant::now();

//     let mut pages_to_export = Vec::new();

//     loop {
//         let mut str = String::new();
//         str += match &read_until(&mut reader, b"</page>") {
//             Ok(str) => str,
//             Err(_) => break
//         };

//         if str.contains("#REDIRECT") {
//             continue;
//         }

//         pages_to_export.push(str);

//         if pages_to_export.len() >= 15 {
//             let batch = std::mem::take(&mut pages_to_export);
//             let _ = thread::spawn(move || {
//                 for page in batch {
//                     export_page(page);
//                 }
//             });
//             pages_to_export.clear();
//         }

//         total_pages += 1;

//         if total_pages >= 1000 {
//             break;
//         }
//     }

//     // println!("{}", total_pages.load(Ordering::Relaxed));
//     println!("Took {}s", start.elapsed().as_secs());
// }

fn parse_links(text: String) -> Result<Vec<String>, Error> {
    let mut results: Vec<String> = vec![];
    for link_match in link_re.captures_iter(&text) {
        let link_type = link_match.get(1);
        let page_link = link_match.get(2);

        if link_type != None || page_link == None {
            continue;
        }

        if results.contains(&page_link.unwrap().as_str().to_string()) {
            continue;
        }

        results.push(page_link.unwrap().as_str().to_string());
    }

    return Ok(results);
}

// pub fn export_page(page: String) {
//     // println!("Page: {}", page);
//     let page_start = Instant::now();

//     let mut reader = xml::EventReader::new(&page);
//     reader.config_mut().trim_text(true);

//     let mut current_tree: Vec<String> = vec![];

//     let mut page: Page = Page::default();
//     let mut txt = Vec::new();

//     loop { 
//         match reader.read_event() {
//             Ok(Event::Start(e)) => unsafe {
//                 current_tree.push(String::from_utf8_unchecked(e.borrow().name().as_ref().to_vec()));
//             }
//             Ok(Event::End(_)) => {
//                 if current_tree.len() == 0 {
//                     continue;
//                 }
//                 let current_text = String::from_iter(txt.clone());
//                 if current_tree.last().unwrap() == "title" {
//                     if current_text.starts_with("Category:") || current_text.starts_with("Talk:") || current_text.starts_with("List of") || 
//                         current_text.starts_with("Lists of") || current_text.ends_with("(disambiguation)") || current_text.starts_with("User:") {
//                             return;
//                         }
//                     page.title = current_text;
//                 } else if current_tree.last().unwrap() == "id" && current_tree[current_tree.len() - 2] == "page" {
//                     page.id = current_text;
//                 } else if current_tree.last().unwrap() == "text" {
//                     page.links = parse_links(current_text).unwrap();
//                 }
//                 txt.clear();
//                 current_tree.pop();
//             }
//             Ok(Event::Text(e)) => {
//                 let data = e.decode().unwrap().into_owned();
//                 txt.push(data);
//             }
//             Ok(Event::Eof) => {
//                 break;
//             }
//             Err(e) => {
//                 panic!("{:?}", e);
//             }
//             _ => {}
//         };
//     }

//     println!("{}: {}, {} links ({}ms)", page.id, page.title, page.links.len(), page_start.elapsed().as_millis());
// }

fn process_batch(file_path: &String, offset: u64) -> Vec<String> {
    let mut file = OpenOptions::new()
        .write(false)
        .read(true)
        .create(false)
        .open(file_path).unwrap();
    file.seek(SeekFrom::Start(offset)).unwrap();
    let reader = BufReader::new(BzDecoder::new(file));

    let xml_reader = EventReader::new(reader);

    let mut current_tree: Vec<String> = vec![];

    let mut page: Page = Page::default();
    let mut txt = Vec::new();

    let mut queries = Vec::new();

    for e in xml_reader { 
        match e {
            Ok(XmlEvent::StartElement { name, .. }) => {
                current_tree.push(name.local_name);
            }
            Ok(XmlEvent::EndElement { .. }) => {
                if current_tree.len() == 0 {
                    continue;
                }
                let current_text = String::from_iter(txt.clone());
                if current_tree.last().unwrap() == "title" {
                    if current_text.starts_with("Category:") || current_text.starts_with("Talk:") || current_text.starts_with("List of") || 
                        current_text.starts_with("Lists of") || current_text.ends_with("(disambiguation)") || current_text.starts_with("User:") {
                            continue;
                        }

                    page.title = current_text;
                } else if current_tree.last().unwrap() == "id" && current_tree[current_tree.len() - 2] == "page" {
                    page.id = current_text;
                } else if current_tree.last().unwrap() == "text" {
                    if current_text.to_lowercase().contains("#redirect") {
                        continue;
                    }
                    page.links = parse_links(current_text).unwrap();
                } else if current_tree.last().unwrap() == "page" {
                    if !page.title.is_empty() {
                        // println!("{:?}", page);
                        // println!("{}: {}, {} links", page.id, page.title, page.links.len());
                        // let mut out = File::create(format!("out/{}.json", filenamify(&page.title))).unwrap();
                        // let _ = write!(out, "{{\"title\":\"{}\",\"id\":\"{}\",\"links\":{:?}}}", page.title, page.id, page.links);
                        queries.push(format!("INSERT INTO links_raw VALUES ('{}', '{}', '[{}]')", 
                            page.title.replace("'", "''"), page.id, page.links.iter().map(|s| format!("\"{}\"", s.replace("'", "''"))).collect::<Vec<_>>().join(",")
                        ));
                    }
                    page = Page::default();
                }
                txt.clear();
                current_tree.pop();
            }
            Ok(XmlEvent::Characters(data)) => {
                txt.push(data);
            }
            Ok(XmlEvent::EndDocument) => {
                break;
            }
            Err(e) => {
                panic!("{:?}", e);
            }
            _ => {}
        };
    }

    return queries;
}

pub fn read_dump(dump_path: &String, index_path: &String) {
    let total_time = Instant::now();

    let file = File::open(index_path).unwrap();
    let decoder = BzDecoder::new(file);
    let file_reader = BufReader::new(decoder);

    let (tx, rx) = crossbeam_channel::bounded::<u64>(512);
    let (query_tx, query_rx) = crossbeam_channel::unbounded::<String>();

    let query_rx = query_rx.clone();
    let sqlite = sqlite::sqlite_init().unwrap();
    let writing_handle = thread::spawn(move || {
        for query in query_rx {
            // println!("{}", query);
            sqlite.execute(query).unwrap();
        }
    });

    let num_workers = thread::available_parallelism().map_or(4, |n| n.get());
    let handles: Vec<_> = (0..num_workers).map(|_| {
        let file_path = dump_path.to_string();
        let rx = rx.clone();
        let query_tx = query_tx.clone();
        thread::spawn(move || {
            for dump in rx {
                // println!("processing {:?}", dump);
                let queries = process_batch(&file_path, dump);
                for query in queries {
                    query_tx.send(query).unwrap();
                }
            }
        })
    }).collect();
    
    drop(rx);

    let mut processed_offsets: Vec<u64> = Vec::new();

    let mut i = 0;
    for line in file_reader.lines() {
        let line = line.unwrap();
        let mut split = line.split(":").collect::<Vec<_>>().into_iter();

        let offset: u64 = split.next().unwrap().parse().unwrap();
        if processed_offsets.contains(&offset) {
            i += 1;
            continue;
        }

        processed_offsets.push(offset);

        // println!("sending {:?}", offset);
        let _ = tx.send(offset);
        i += 1;

        if i >= 10000 {
            break;
        }
    }

    drop(tx);
    drop(query_tx);
    
    for h in handles { h.join().unwrap(); }
    writing_handle.join().unwrap();

    println!("Total time: {}ms", total_time.elapsed().as_millis());
}