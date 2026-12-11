fn main() {
    let text = std::fs::read_to_string(".tmp/media.txt").unwrap();
    let (np, total) = media_core::parse::parse_media(&text);
    println!("total={} app={:?} pkg={:?} title={:?} artist={:?} state={} pos={}",
        total, np.app, np.package, np.title, np.artist, np.state, np.position_ms);
}
