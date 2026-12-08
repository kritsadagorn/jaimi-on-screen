//! Unpack a zip with Jaimi's reader, to check it against other tools: `unzip <file.zip> <folder>`.

use jaimi_fetch::zip::Zip;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [zip, out] = args.as_slice() else {
        eprintln!("usage: unzip <file.zip> <folder>");
        std::process::exit(2);
    };
    let mut z = Zip::open(std::fs::File::open(zip).expect("open the zip")).expect("read the zip");
    let names: Vec<String> = z.names().map(String::from).collect();
    std::fs::create_dir_all(out).expect("make the folder");
    for n in &names {
        let bytes = z.read(n).unwrap_or_else(|e| panic!("{n}: {e}"));
        std::fs::write(std::path::Path::new(out).join(n), bytes).expect("write");
    }
    println!("{} files", names.len());
}
